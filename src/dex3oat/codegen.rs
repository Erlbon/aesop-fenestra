use std::collections::HashMap;
use std::rc::Rc;

use crate::dex3oat::deopt::ResumePoint;
use crate::dex3oat::reg_type::RegType;
use crate::dex3oat::verifier::RegisterLine;
use crate::dex3oat::wir::{
    ArrayElem, CmpBias, ConvKind, FloatBinKind, IfCmp, IntBinKind, InvokeKind, LongBinKind,
    ShiftKind, WirOp,
};
use crate::jit::{
    CompiledMethod, JitBinOp, JitCmp, JitConvKind, JitDoubleUnOp, JitFloatCmpBias, JitFloatOp,
    JitFloatToIntIntrinsic, JitFloatUnOp, JitIntIntrinsic1, JitIntIntrinsic2, JitLitOp,
    JitLongBinOp, JitLongToIntIntrinsic, JitOp, JitShiftOp, JitUnOp, ObjectOp,
};

// cite: art intrinsics_list.h#INTRINSICS_LIST
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeIntrinsic {
    NoopVoid,
    NullAssert(u8),
    RequireNonNull,
    ConstZero,
    FloatToRawIntBits,
    FloatToIntBits,
    FloatIntBitsToFloat,
    FloatIsNaN,
    FloatIsInfinite,
    FloatAbs,
    FloatMin,
    FloatMax,
    FloatRound,
    DoubleToRawLongBits,
    DoubleToLongBits,
    DoubleLongBitsToDouble,
    DoubleIsNaN,
    DoubleFloor,
    DoubleCeil,
    DoubleSqrt,
    DoubleMin,
    DoubleMax,
    IntRotl,
    IntRotr,
    IntBitCount,
    IntClz,
    IntCtz,
    IntIdentity,
    IntMin,
    IntMax,
    IntAbs,
    IntCompare,
    IntSignum,
    IntHighestOneBit,
    IntLowestOneBit,
    BoolHashCode,
    LongCtz,
    LongClz,
    LongBitCount,
    LongHashCode,
    LongCompare,
    LongCompareUnsigned,
    LongSignum,
    LongRotl,
    LongRotr,
    LongMin,
    LongMax,
    LongAbs,
    EnumOrdinal,
    EnumCompareTo,
}

// cite: art intrinsics_list.h#INTRINSICS_LIST
pub fn native_intrinsic_consumes(
    op: &WirOp,
    next: Option<&WirOp>,
    intrinsics: &HashMap<u32, NativeIntrinsic>,
) -> Option<usize> {
    let WirOp::Invoke {
        dex_kind,
        method_index,
        args,
        ..
    } = op
    else {
        return None;
    };
    let intrinsic = *intrinsics.get(method_index)?;
    match intrinsic {
        NativeIntrinsic::NoopVoid => {
            (*dex_kind == InvokeKind::Direct && (args.len() == 1 || args.len() == 2)).then_some(1)
        }
        NativeIntrinsic::NullAssert(arg_idx) => {
            (*dex_kind == InvokeKind::Static && usize::from(arg_idx) < args.len()).then_some(1)
        }
        NativeIntrinsic::RequireNonNull => {
            if *dex_kind != InvokeKind::Static || args.is_empty() || args.len() > 2 {
                return None;
            }
            Some(if matches!(next, Some(WirOp::MoveResult { .. })) {
                2
            } else {
                1
            })
        }
        NativeIntrinsic::ConstZero => {
            (args.is_empty() && matches!(next, Some(WirOp::MoveResult { .. }))).then_some(2)
        }
        NativeIntrinsic::FloatToRawIntBits
        | NativeIntrinsic::FloatToIntBits
        | NativeIntrinsic::FloatIntBitsToFloat
        | NativeIntrinsic::FloatIsNaN
        | NativeIntrinsic::FloatIsInfinite
        | NativeIntrinsic::FloatAbs
        | NativeIntrinsic::FloatRound
        | NativeIntrinsic::IntBitCount
        | NativeIntrinsic::IntClz
        | NativeIntrinsic::IntCtz
        | NativeIntrinsic::IntIdentity
        | NativeIntrinsic::IntAbs
        | NativeIntrinsic::IntSignum
        | NativeIntrinsic::IntHighestOneBit
        | NativeIntrinsic::IntLowestOneBit
        | NativeIntrinsic::BoolHashCode => {
            (args.len() == 1 && matches!(next, Some(WirOp::MoveResult { .. }))).then_some(2)
        }
        NativeIntrinsic::EnumOrdinal => (*dex_kind == InvokeKind::Virtual
            && args.len() == 1
            && matches!(next, Some(WirOp::MoveResult { .. })))
        .then_some(2),
        NativeIntrinsic::EnumCompareTo => (*dex_kind == InvokeKind::Virtual
            && args.len() == 2
            && matches!(next, Some(WirOp::MoveResult { .. })))
        .then_some(2),
        NativeIntrinsic::IntRotl
        | NativeIntrinsic::IntRotr
        | NativeIntrinsic::IntMin
        | NativeIntrinsic::IntMax
        | NativeIntrinsic::IntCompare
        | NativeIntrinsic::FloatMin
        | NativeIntrinsic::FloatMax
        | NativeIntrinsic::DoubleToRawLongBits
        | NativeIntrinsic::DoubleToLongBits
        | NativeIntrinsic::DoubleLongBitsToDouble
        | NativeIntrinsic::DoubleIsNaN
        | NativeIntrinsic::DoubleFloor
        | NativeIntrinsic::DoubleCeil
        | NativeIntrinsic::DoubleSqrt
        | NativeIntrinsic::LongCtz
        | NativeIntrinsic::LongClz
        | NativeIntrinsic::LongBitCount
        | NativeIntrinsic::LongHashCode
        | NativeIntrinsic::LongSignum
        | NativeIntrinsic::LongAbs => {
            (args.len() == 2 && matches!(next, Some(WirOp::MoveResult { .. }))).then_some(2)
        }
        NativeIntrinsic::LongRotl | NativeIntrinsic::LongRotr => {
            (args.len() == 3 && matches!(next, Some(WirOp::MoveResult { .. }))).then_some(2)
        }
        NativeIntrinsic::LongMin
        | NativeIntrinsic::LongMax
        | NativeIntrinsic::LongCompare
        | NativeIntrinsic::LongCompareUnsigned
        | NativeIntrinsic::DoubleMin
        | NativeIntrinsic::DoubleMax => {
            (args.len() == 4 && matches!(next, Some(WirOp::MoveResult { .. }))).then_some(2)
        }
    }
}

// cite: art dex_instruction_list.h#ADD_INT, SUB_INT, MUL_INT, AND_INT, OR_INT, XOR_INT, SHL_INT, SHR_INT, USHR_INT
fn bin_kind(kind: IntBinKind) -> Option<JitBinOp> {
    Some(match kind {
        IntBinKind::Add => JitBinOp::Add,
        IntBinKind::Sub => JitBinOp::Sub,
        IntBinKind::Mul => JitBinOp::Mul,
        IntBinKind::And => JitBinOp::And,
        IntBinKind::Or => JitBinOp::Or,
        IntBinKind::Xor => JitBinOp::Xor,
        IntBinKind::Shl => JitBinOp::Shl,
        IntBinKind::Shr => JitBinOp::Shr,
        IntBinKind::Ushr => JitBinOp::Ushr,
        IntBinKind::Rsub | IntBinKind::Div | IntBinKind::Rem => return None,
    })
}

// cite: art dex_instruction_list.h#ADD_INT_LIT8, RSUB_INT_LIT8, MUL_INT_LIT8, AND_INT_LIT8, OR_INT_LIT8, XOR_INT_LIT8, SHL_INT_LIT8, SHR_INT_LIT8, USHR_INT_LIT8
fn lit_kind(kind: IntBinKind) -> Option<JitLitOp> {
    Some(match kind {
        IntBinKind::Add => JitLitOp::Add,
        IntBinKind::Rsub => JitLitOp::RSub,
        IntBinKind::Mul => JitLitOp::Mul,
        IntBinKind::And => JitLitOp::And,
        IntBinKind::Or => JitLitOp::Or,
        IntBinKind::Xor => JitLitOp::Xor,
        IntBinKind::Shl => JitLitOp::Shl,
        IntBinKind::Shr => JitLitOp::Shr,
        IntBinKind::Ushr => JitLitOp::Ushr,
        IntBinKind::Sub | IntBinKind::Div | IntBinKind::Rem => return None,
    })
}

// cite: art dex_instruction_list.h#IF_EQ, IF_NE, IF_LT, IF_GE, IF_GT, IF_LE
fn cmp_kind(cmp: IfCmp) -> JitCmp {
    match cmp {
        IfCmp::Eq => JitCmp::Eq,
        IfCmp::Ne => JitCmp::Ne,
        IfCmp::Lt => JitCmp::Lt,
        IfCmp::Ge => JitCmp::Ge,
        IfCmp::Gt => JitCmp::Gt,
        IfCmp::Le => JitCmp::Le,
    }
}

// cite: art interpreter_switch_impl-inl.h#HandleCmpl, HandleCmpg
fn float_cmp_bias(bias: CmpBias) -> JitFloatCmpBias {
    match bias {
        CmpBias::Less => JitFloatCmpBias::Less,
        CmpBias::Greater => JitFloatCmpBias::Greater,
    }
}

// cite: art jit.cc#CompileMethod
pub fn wir_to_jitops(wir: &[(usize, WirOp)]) -> Option<Vec<JitOp>> {
    let index_of_pc: HashMap<usize, usize> = wir
        .iter()
        .enumerate()
        .map(|(index, (pc, _))| (*pc, index))
        .collect();
    let target = |pc: usize| index_of_pc.get(&pc).copied();

    let mut ops = Vec::with_capacity(wir.len());
    for (_, op) in wir {
        ops.push(match op {
            WirOp::ConstInt { dst, value } => JitOp::Const {
                dst: *dst,
                literal: *value,
            },
            WirOp::Move { dst, src, ty } if ty.is_category1_int() => JitOp::Move {
                dst: *dst,
                src: *src,
            },
            WirOp::IntBinOp { dst, a, b, kind } => JitOp::BinOp {
                dst: *dst,
                a: *a,
                b: *b,
                kind: bin_kind(*kind)?,
            },
            WirOp::IntBinLit {
                dst,
                src,
                literal,
                kind,
            } => JitOp::BinOpLit {
                dst: *dst,
                src: *src,
                literal: *literal,
                kind: lit_kind(*kind)?,
            },
            WirOp::IntNeg { dst, src } => JitOp::UnOp {
                dst: *dst,
                src: *src,
                kind: JitUnOp::Neg,
            },
            WirOp::IntNot { dst, src } => JitOp::UnOp {
                dst: *dst,
                src: *src,
                kind: JitUnOp::Not,
            },
            WirOp::Goto { target: pc } => JitOp::Goto {
                target: target(*pc)?,
            },
            WirOp::IfCmp {
                a,
                b,
                cmp,
                target: pc,
            } => JitOp::IfCmp {
                a: *a,
                b: *b,
                cmp: cmp_kind(*cmp),
                target: target(*pc)?,
            },
            WirOp::IfZero { a, cmp, target: pc } => JitOp::IfZero {
                a: *a,
                cmp: cmp_kind(*cmp),
                target: target(*pc)?,
            },
            WirOp::Return { src, ty } if ty.is_category1_int() => JitOp::Return { src: *src },
            _ => return None,
        });
    }
    Some(ops)
}

// cite: art jit.cc#CompileMethod
pub fn compile_wir(wir: &[(usize, WirOp)], register_count: u16) -> Option<CompiledMethod> {
    crate::jit::compile(&wir_to_jitops(wir)?, register_count)
}

// cite: art code_generator.cc#GenerateFrameEntry
fn is_int_field(ty: RegType) -> bool {
    ty.is_category1_int() || ty == RegType::Float
}

// cite: art optimizing_compiler.cc#TryCompile
pub fn wir_to_object_ops(
    wir: &[(usize, WirOp)],
    float_to_bits: &std::collections::HashSet<u32>,
    bits_to_float: &std::collections::HashSet<u32>,
) -> Option<Vec<ObjectOp>> {
    let mut intrinsics = HashMap::with_capacity(float_to_bits.len() + bits_to_float.len());
    for &idx in float_to_bits {
        intrinsics.insert(idx, NativeIntrinsic::FloatToRawIntBits);
    }
    for &idx in bits_to_float {
        intrinsics.insert(idx, NativeIntrinsic::FloatIntBitsToFloat);
    }
    wir_to_object_ops_with_intrinsics(wir, &intrinsics, None)
}

pub type InlinedVerifiedMap = HashMap<(u32, Rc<str>), Rc<Vec<Option<RegisterLine>>>>;

// cite: art optimizing_compiler.cc#TryCompile
// cite: art intrinsics_list.h#INTRINSICS_LIST
pub fn wir_to_object_ops_with_intrinsics(
    wir: &[(usize, WirOp)],
    intrinsics: &HashMap<u32, NativeIntrinsic>,
    verified: Option<(
        &[Option<RegisterLine>],
        &HashMap<u32, Vec<ResumePoint>>,
        u16,
    )>,
) -> Option<Vec<ObjectOp>> {
    wir_to_object_ops_with_inlined_verified(wir, intrinsics, verified, None)
}

// cite: art optimizing_compiler.cc#TryCompile
// cite: art intrinsics_list.h#INTRINSICS_LIST
// cite: art method_verifier.cc#CodeFlowVerifyInstruction
pub fn wir_to_object_ops_with_inlined_verified(
    wir: &[(usize, WirOp)],
    intrinsics: &HashMap<u32, NativeIntrinsic>,
    verified: Option<(
        &[Option<RegisterLine>],
        &HashMap<u32, Vec<ResumePoint>>,
        u16,
    )>,
    inlined_verified: Option<&InlinedVerifiedMap>,
) -> Option<Vec<ObjectOp>> {
    let lookup_verified = |pc: usize, reg: u16| -> Option<RegType> {
        let (lines, deopt, orig_regs) = verified?;
        match deopt.get(&(pc as u32)) {
            Some(stack) if stack.len() > 1 => {
                let top = stack.last()?;
                if reg < top.reg_base || reg >= top.reg_base.saturating_add(top.reg_count) {
                    return None;
                }
                let callee_reg = (reg - top.reg_base) as usize;
                let class_desc = top.declaring_class_descriptor.as_ref()?;
                let callee_lines =
                    inlined_verified?.get(&(top.method_index, Rc::clone(class_desc)))?;
                callee_lines
                    .get(top.dex_pc)?
                    .as_ref()?
                    .get(callee_reg)
                    .copied()
            }
            Some(stack) if stack.len() == 1 => {
                if reg >= orig_regs {
                    return None;
                }
                lines
                    .get(stack[0].dex_pc)?
                    .as_ref()?
                    .get(reg as usize)
                    .copied()
            }
            Some(_) => None,
            None => {
                if reg >= orig_regs {
                    return None;
                }
                lines.get(pc)?.as_ref()?.get(reg as usize).copied()
            }
        }
    };
    let mut op_index_of_pc: HashMap<usize, usize> = HashMap::with_capacity(wir.len());
    let mut pending_targets: Vec<(usize, usize)> = Vec::new();
    let mut pending_switches: Vec<(usize, Vec<(i32, usize)>, usize)> = Vec::new();
    let mut ops = Vec::with_capacity(wir.len());
    let mut i = 0;
    while i < wir.len() {
        let (pc_usize, op) = &wir[i];
        let pc = u32::try_from(*pc_usize).ok()?;
        op_index_of_pc.insert(*pc_usize, ops.len());
        let next_op = wir.get(i + 1).map(|(_, o)| o);
        if let Some(consumed) = native_intrinsic_consumes(op, next_op, intrinsics) {
            if let WirOp::Invoke {
                method_index, args, ..
            } = op
            {
                let intrinsic = intrinsics[method_index];
                match intrinsic {
                    NativeIntrinsic::NoopVoid => {
                        i += consumed;
                        continue;
                    }
                    NativeIntrinsic::NullAssert(arg_idx) => {
                        ops.push(ObjectOp::CheckNonNull {
                            reg: args[usize::from(arg_idx)],
                            pc,
                        });
                        i += consumed;
                        continue;
                    }
                    NativeIntrinsic::RequireNonNull => {
                        ops.push(ObjectOp::CheckNonNull { reg: args[0], pc });
                        if let Some(WirOp::MoveResult { dst, .. }) = next_op {
                            if *dst != args[0] {
                                ops.push(ObjectOp::Move {
                                    dst: *dst,
                                    src: args[0],
                                });
                            }
                        }
                        i += consumed;
                        continue;
                    }
                    other => {
                        if let Some(WirOp::MoveResult { dst, .. }) = next_op {
                            let emitted = match other {
                                NativeIntrinsic::ConstZero => ObjectOp::Const {
                                    dst: *dst,
                                    literal: 0,
                                },
                                NativeIntrinsic::FloatToRawIntBits => ObjectOp::FloatBits {
                                    dst: *dst,
                                    src: args[0],
                                    pc,
                                },
                                NativeIntrinsic::FloatToIntBits => ObjectOp::FloatToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitFloatToIntIntrinsic::ToIntBits,
                                    pc,
                                },
                                NativeIntrinsic::FloatIntBitsToFloat => ObjectOp::BitsToFloat {
                                    dst: *dst,
                                    src: args[0],
                                    pc,
                                },
                                NativeIntrinsic::FloatIsNaN => ObjectOp::FloatToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitFloatToIntIntrinsic::IsNaN,
                                    pc,
                                },
                                NativeIntrinsic::FloatIsInfinite => ObjectOp::FloatToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitFloatToIntIntrinsic::IsInfinite,
                                    pc,
                                },
                                NativeIntrinsic::FloatAbs => ObjectOp::FloatUnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitFloatUnOp::Abs,
                                    pc,
                                },
                                NativeIntrinsic::FloatMin => ObjectOp::FloatBinOp {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitFloatOp::Min,
                                    pc,
                                },
                                NativeIntrinsic::FloatMax => ObjectOp::FloatBinOp {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitFloatOp::Max,
                                    pc,
                                },
                                NativeIntrinsic::FloatRound => ObjectOp::FloatToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitFloatToIntIntrinsic::Round,
                                    pc,
                                },
                                NativeIntrinsic::DoubleToRawLongBits
                                | NativeIntrinsic::DoubleLongBitsToDouble => ObjectOp::MoveWide {
                                    dst: *dst,
                                    src: args[0],
                                    pc,
                                },
                                NativeIntrinsic::DoubleToLongBits => ObjectOp::DoubleUnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitDoubleUnOp::ToLongBits,
                                    pc,
                                },
                                NativeIntrinsic::DoubleIsNaN => ObjectOp::LongToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitLongToIntIntrinsic::DoubleIsNaN,
                                    pc,
                                },
                                NativeIntrinsic::DoubleFloor => ObjectOp::DoubleUnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitDoubleUnOp::Floor,
                                    pc,
                                },
                                NativeIntrinsic::DoubleCeil => ObjectOp::DoubleUnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitDoubleUnOp::Ceil,
                                    pc,
                                },
                                NativeIntrinsic::DoubleSqrt => ObjectOp::DoubleUnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitDoubleUnOp::Sqrt,
                                    pc,
                                },
                                NativeIntrinsic::DoubleMin => ObjectOp::DoubleBinOp {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[2],
                                    kind: JitFloatOp::Min,
                                    pc,
                                },
                                NativeIntrinsic::DoubleMax => ObjectOp::DoubleBinOp {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[2],
                                    kind: JitFloatOp::Max,
                                    pc,
                                },
                                NativeIntrinsic::IntRotl => ObjectOp::IntIntrinsic2 {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitIntIntrinsic2::Rotl,
                                    pc,
                                },
                                NativeIntrinsic::IntRotr => ObjectOp::IntIntrinsic2 {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitIntIntrinsic2::Rotr,
                                    pc,
                                },
                                NativeIntrinsic::IntMin => ObjectOp::IntIntrinsic2 {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitIntIntrinsic2::Min,
                                    pc,
                                },
                                NativeIntrinsic::IntMax => ObjectOp::IntIntrinsic2 {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitIntIntrinsic2::Max,
                                    pc,
                                },
                                NativeIntrinsic::IntCompare => ObjectOp::IntIntrinsic2 {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    kind: JitIntIntrinsic2::Compare,
                                    pc,
                                },
                                NativeIntrinsic::IntBitCount => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::BitCount,
                                    pc,
                                },
                                NativeIntrinsic::IntClz => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::Clz,
                                    pc,
                                },
                                NativeIntrinsic::IntCtz => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::Ctz,
                                    pc,
                                },
                                NativeIntrinsic::IntSignum => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::Signum,
                                    pc,
                                },
                                NativeIntrinsic::IntHighestOneBit => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::HighestOneBit,
                                    pc,
                                },
                                NativeIntrinsic::IntLowestOneBit => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::LowestOneBit,
                                    pc,
                                },
                                NativeIntrinsic::BoolHashCode => ObjectOp::IntIntrinsic1 {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitIntIntrinsic1::BoolHashCode,
                                    pc,
                                },
                                NativeIntrinsic::IntIdentity => ObjectOp::MoveInt {
                                    dst: *dst,
                                    src: args[0],
                                    pc,
                                },
                                NativeIntrinsic::IntAbs => ObjectOp::UnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitUnOp::Abs,
                                    pc,
                                },
                                NativeIntrinsic::LongCtz => ObjectOp::LongToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitLongToIntIntrinsic::Ctz,
                                    pc,
                                },
                                NativeIntrinsic::LongClz => ObjectOp::LongToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitLongToIntIntrinsic::Clz,
                                    pc,
                                },
                                NativeIntrinsic::LongBitCount => ObjectOp::LongToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitLongToIntIntrinsic::BitCount,
                                    pc,
                                },
                                NativeIntrinsic::LongHashCode => ObjectOp::LongToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitLongToIntIntrinsic::HashCode,
                                    pc,
                                },
                                NativeIntrinsic::LongSignum => ObjectOp::LongToIntIntrinsic {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitLongToIntIntrinsic::Signum,
                                    pc,
                                },
                                NativeIntrinsic::LongCompare => ObjectOp::LongCmpIntrinsic {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[2],
                                    unsigned: false,
                                    pc,
                                },
                                NativeIntrinsic::LongCompareUnsigned => {
                                    ObjectOp::LongCmpIntrinsic {
                                        dst: *dst,
                                        a: args[0],
                                        b: args[2],
                                        unsigned: true,
                                        pc,
                                    }
                                }
                                NativeIntrinsic::LongRotl => ObjectOp::LongShift {
                                    dst: *dst,
                                    src: args[0],
                                    amount: args[2],
                                    kind: JitShiftOp::Rotl,
                                    pc,
                                },
                                NativeIntrinsic::LongRotr => ObjectOp::LongShift {
                                    dst: *dst,
                                    src: args[0],
                                    amount: args[2],
                                    kind: JitShiftOp::Rotr,
                                    pc,
                                },
                                NativeIntrinsic::LongMin => ObjectOp::LongBinOp {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[2],
                                    kind: JitLongBinOp::Min,
                                },
                                NativeIntrinsic::LongMax => ObjectOp::LongBinOp {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[2],
                                    kind: JitLongBinOp::Max,
                                },
                                NativeIntrinsic::LongAbs => ObjectOp::LongUnOp {
                                    dst: *dst,
                                    src: args[0],
                                    kind: JitUnOp::Abs,
                                    pc,
                                },
                                NativeIntrinsic::EnumOrdinal => ObjectOp::EnumOrdinal {
                                    dst: *dst,
                                    obj: args[0],
                                    pc,
                                },
                                NativeIntrinsic::EnumCompareTo => ObjectOp::EnumCompareTo {
                                    dst: *dst,
                                    a: args[0],
                                    b: args[1],
                                    pc,
                                },
                                NativeIntrinsic::NoopVoid
                                | NativeIntrinsic::NullAssert(_)
                                | NativeIntrinsic::RequireNonNull => {
                                    unreachable!()
                                }
                            };
                            ops.push(emitted);
                            i += consumed;
                            continue;
                        }
                    }
                }
            }
        }
        ops.push(match op {
            WirOp::ConstInt { dst, value } => ObjectOp::Const {
                dst: *dst,
                literal: *value,
            },
            WirOp::IntBinOp { dst, a, b, kind } => match kind {
                IntBinKind::Div => ObjectOp::IntDivRem {
                    dst: *dst,
                    a: *a,
                    b: *b,
                    is_rem: false,
                    pc,
                },
                IntBinKind::Rem => ObjectOp::IntDivRem {
                    dst: *dst,
                    a: *a,
                    b: *b,
                    is_rem: true,
                    pc,
                },
                _ => ObjectOp::BinOp {
                    dst: *dst,
                    a: *a,
                    b: *b,
                    kind: bin_kind(*kind)?,
                },
            },
            WirOp::Move { dst, src, ty } if ty.is_category1_int() => ObjectOp::MoveInt {
                dst: *dst,
                src: *src,
                pc,
            },
            WirOp::Move { dst, src, ty } if *ty == RegType::Float || ty.is_reference() => {
                ObjectOp::Move {
                    dst: *dst,
                    src: *src,
                }
            }
            WirOp::Move { dst, src, ty }
                if matches!(ty, RegType::LongLo | RegType::DoubleLo | RegType::Const64Lo) =>
            {
                ObjectOp::MoveWide {
                    dst: *dst,
                    src: *src,
                    pc,
                }
            }
            WirOp::FieldGet {
                dst,
                obj,
                ty,
                field_index,
                ..
            } => {
                if ty.is_category1_int() {
                    ObjectOp::IgetInt {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if *ty == RegType::Float {
                    ObjectOp::IgetFloat {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if ty.is_reference() {
                    ObjectOp::IgetObject {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if matches!(ty, RegType::LongLo | RegType::DoubleLo) {
                    ObjectOp::IgetLong {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else {
                    return None;
                }
            }
            WirOp::FieldSet {
                obj,
                src,
                ty,
                field_index,
                ..
            } => {
                if ty.is_category1_int() {
                    ObjectOp::IputInt {
                        val: *src,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if *ty == RegType::Float
                    || ty.is_reference()
                    || matches!(ty, RegType::LongLo | RegType::DoubleLo)
                {
                    ObjectOp::IputField {
                        val: *src,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else {
                    return None;
                }
            }
            WirOp::IntBinLit {
                dst,
                src,
                literal,
                kind,
            } => match kind {
                IntBinKind::Div => ObjectOp::IntDivRemLit {
                    dst: *dst,
                    src: *src,
                    literal: *literal,
                    is_rem: false,
                    pc,
                },
                IntBinKind::Rem => ObjectOp::IntDivRemLit {
                    dst: *dst,
                    src: *src,
                    literal: *literal,
                    is_rem: true,
                    pc,
                },
                _ => ObjectOp::BinOpLit {
                    dst: *dst,
                    src: *src,
                    literal: *literal,
                    kind: lit_kind(*kind)?,
                    pc,
                },
            },
            WirOp::IntNeg { dst, src } => ObjectOp::UnOp {
                dst: *dst,
                src: *src,
                kind: JitUnOp::Neg,
                pc,
            },
            WirOp::IntNot { dst, src } => ObjectOp::UnOp {
                dst: *dst,
                src: *src,
                kind: JitUnOp::Not,
                pc,
            },
            // cite: art interpreter_switch_impl-inl.h#NEG_LONG, NOT_LONG
            WirOp::LongNeg { dst, src } => ObjectOp::LongUnOp {
                dst: *dst,
                src: *src,
                kind: JitUnOp::Neg,
                pc,
            },
            WirOp::LongNot { dst, src } => ObjectOp::LongUnOp {
                dst: *dst,
                src: *src,
                kind: JitUnOp::Not,
                pc,
            },
            WirOp::HandlerFieldGet {
                dst,
                obj,
                field_index,
                ty,
            } => {
                if ty.is_category1_int() {
                    ObjectOp::IgetInt {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if *ty == RegType::Float {
                    ObjectOp::IgetFloat {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if ty.is_reference() {
                    ObjectOp::IgetObject {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if matches!(ty, RegType::LongLo | RegType::DoubleLo) {
                    ObjectOp::IgetLong {
                        dst: *dst,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else {
                    return None;
                }
            }
            WirOp::HandlerFieldSet {
                obj,
                src,
                field_index,
                ty,
            } => {
                if ty.is_category1_int() {
                    ObjectOp::IputInt {
                        val: *src,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else if *ty == RegType::Float
                    || ty.is_reference()
                    || matches!(ty, RegType::LongLo | RegType::DoubleLo)
                {
                    ObjectOp::IputField {
                        val: *src,
                        obj: *obj,
                        field_index: *field_index,
                        pc,
                    }
                } else {
                    return None;
                }
            }
            WirOp::StaticGet {
                dst,
                field_index,
                ty,
            } => {
                if ty.is_category1_int() {
                    ObjectOp::SgetInt {
                        dst: *dst,
                        field_index: *field_index,
                        pc,
                    }
                } else if *ty == RegType::Float {
                    ObjectOp::SgetFloat {
                        dst: *dst,
                        field_index: *field_index,
                        pc,
                    }
                } else if ty.is_reference() {
                    ObjectOp::SgetObject {
                        dst: *dst,
                        field_index: *field_index,
                        pc,
                    }
                } else if matches!(ty, RegType::LongLo | RegType::DoubleLo) {
                    ObjectOp::SgetLong {
                        dst: *dst,
                        field_index: *field_index,
                        pc,
                    }
                } else {
                    return None;
                }
            }
            WirOp::StaticPut {
                src,
                field_index,
                wide,
            } => ObjectOp::SputField {
                val: *src,
                field_index: *field_index,
                wide: *wide,
                pc,
            },
            WirOp::NewInstance { dst, type_index } => ObjectOp::NewInstance {
                dst: *dst,
                type_index: *type_index,
                pc,
            },
            WirOp::ConstString { dst, string_index } => ObjectOp::ConstString {
                dst: *dst,
                string_index: *string_index,
                pc,
            },
            WirOp::ConstClass { dst, type_index } => ObjectOp::ConstClass {
                dst: *dst,
                type_index: *type_index,
                pc,
            },
            WirOp::InstanceOf {
                dst,
                reg,
                type_index,
            } => ObjectOp::InstanceOf {
                dst: *dst,
                reg: *reg,
                type_index: *type_index,
                pc,
            },
            WirOp::Invoke { .. } => ObjectOp::Invoke { pc },
            WirOp::MoveResult { dst, ty } => {
                if ty.is_category1_int() {
                    ObjectOp::MoveResultInt { dst: *dst, pc }
                } else {
                    ObjectOp::MoveResult {
                        dst: *dst,
                        wide: matches!(ty, RegType::LongLo | RegType::DoubleLo),
                        pc,
                    }
                }
            }
            WirOp::Goto { target: t } => {
                pending_targets.push((ops.len(), *t));
                ObjectOp::Goto { target: 0 }
            }
            WirOp::IfCmp {
                a,
                b,
                cmp,
                target: t,
            } => {
                pending_targets.push((ops.len(), *t));
                let known_int = matches!(cmp, IfCmp::Lt | IfCmp::Ge | IfCmp::Gt | IfCmp::Le)
                    || (lookup_verified(*pc_usize, *a).is_some_and(RegType::is_category1_int)
                        && lookup_verified(*pc_usize, *b).is_some_and(RegType::is_category1_int));
                if known_int {
                    ObjectOp::IfCmpInt {
                        a: *a,
                        b: *b,
                        cmp: cmp_kind(*cmp),
                        target: 0,
                        pc,
                    }
                } else {
                    ObjectOp::IfCmp {
                        a: *a,
                        b: *b,
                        cmp: cmp_kind(*cmp),
                        target: 0,
                        pc,
                    }
                }
            }
            WirOp::IfZero { a, cmp, target: t } => {
                pending_targets.push((ops.len(), *t));
                if matches!(cmp, IfCmp::Lt | IfCmp::Ge | IfCmp::Gt | IfCmp::Le)
                    || lookup_verified(*pc_usize, *a).is_some_and(RegType::is_category1_int)
                {
                    ObjectOp::IfZeroInt {
                        a: *a,
                        cmp: cmp_kind(*cmp),
                        target: 0,
                        pc,
                    }
                } else if lookup_verified(*pc_usize, *a).is_some_and(RegType::is_reference) {
                    ObjectOp::IfZeroRef {
                        a: *a,
                        eq: *cmp == IfCmp::Eq,
                        target: 0,
                        pc,
                    }
                } else {
                    ObjectOp::IfZero {
                        a: *a,
                        cmp: cmp_kind(*cmp),
                        target: 0,
                        pc,
                    }
                }
            }
            WirOp::Switch {
                value,
                cases,
                default_target,
            } => {
                pending_switches.push((ops.len(), cases.clone(), *default_target));
                ObjectOp::Switch {
                    reg: *value,
                    cases: Vec::new(),
                    default_target: 0,
                    pc,
                }
            }
            WirOp::CheckCast { reg, type_index } => ObjectOp::CheckCast {
                reg: *reg,
                type_index: *type_index,
                pc,
            },
            WirOp::Return { src, ty } => {
                if ty.is_reference() {
                    ObjectOp::ReturnObject { src: *src }
                } else if is_int_field(*ty)
                    || matches!(
                        ty,
                        RegType::Float | RegType::LongLo | RegType::DoubleLo | RegType::Const64Lo
                    )
                {
                    ObjectOp::Return { src: *src, pc }
                } else {
                    return None;
                }
            }
            WirOp::ReturnVoid => ObjectOp::ReturnVoid,
            // cite: art dex_instruction_list.h#THROW
            WirOp::Throw { .. } => ObjectOp::Bail { pc },
            WirOp::LongConst { dst, value } => ObjectOp::LongConst {
                dst: *dst,
                value: *value,
            },
            WirOp::LongBinOp { dst, a, b, kind } => match kind {
                LongBinKind::Div => ObjectOp::LongDivRem {
                    dst: *dst,
                    a: *a,
                    b: *b,
                    is_rem: false,
                    pc,
                },
                LongBinKind::Rem => ObjectOp::LongDivRem {
                    dst: *dst,
                    a: *a,
                    b: *b,
                    is_rem: true,
                    pc,
                },
                _ => ObjectOp::LongBinOp {
                    dst: *dst,
                    a: *a,
                    b: *b,
                    kind: match kind {
                        LongBinKind::Add => JitLongBinOp::Add,
                        LongBinKind::Sub => JitLongBinOp::Sub,
                        LongBinKind::Mul => JitLongBinOp::Mul,
                        LongBinKind::And => JitLongBinOp::And,
                        LongBinKind::Or => JitLongBinOp::Or,
                        LongBinKind::Xor => JitLongBinOp::Xor,
                        LongBinKind::Div | LongBinKind::Rem => unreachable!(),
                    },
                },
            },
            WirOp::FloatBinOp { dst, a, b, kind } => ObjectOp::FloatBinOp {
                dst: *dst,
                a: *a,
                b: *b,
                kind: match kind {
                    FloatBinKind::Add => JitFloatOp::Add,
                    FloatBinKind::Sub => JitFloatOp::Sub,
                    FloatBinKind::Mul => JitFloatOp::Mul,
                    FloatBinKind::Div => JitFloatOp::Div,
                    FloatBinKind::Rem => JitFloatOp::Rem,
                },
                pc,
            },
            // cite: art interpreter_switch_impl-inl.h#ADD_DOUBLE, SUB_DOUBLE, MUL_DOUBLE, DIV_DOUBLE, REM_DOUBLE
            WirOp::DoubleBinOp { dst, a, b, kind } => ObjectOp::DoubleBinOp {
                dst: *dst,
                a: *a,
                b: *b,
                kind: match kind {
                    FloatBinKind::Add => JitFloatOp::Add,
                    FloatBinKind::Sub => JitFloatOp::Sub,
                    FloatBinKind::Mul => JitFloatOp::Mul,
                    FloatBinKind::Div => JitFloatOp::Div,
                    FloatBinKind::Rem => JitFloatOp::Rem,
                },
                pc,
            },
            // cite: art interpreter_switch_impl-inl.h#NEG_DOUBLE
            WirOp::DoubleNeg { dst, src } => ObjectOp::DoubleNeg {
                dst: *dst,
                src: *src,
                pc,
            },
            // cite: art interpreter_switch_impl-inl.h#CMPL_FLOAT, CMPG_FLOAT
            WirOp::CmpFloat { dst, a, b, bias } => ObjectOp::CmpFloat {
                dst: *dst,
                a: *a,
                b: *b,
                bias: float_cmp_bias(*bias),
                pc,
            },
            // cite: art interpreter_switch_impl-inl.h#CMPL_DOUBLE, CMPG_DOUBLE
            WirOp::CmpDouble { dst, a, b, bias } => ObjectOp::CmpDouble {
                dst: *dst,
                a: *a,
                b: *b,
                bias: float_cmp_bias(*bias),
                pc,
            },
            WirOp::LongShift {
                dst,
                src,
                amount,
                kind,
            } => ObjectOp::LongShift {
                dst: *dst,
                src: *src,
                amount: *amount,
                kind: match kind {
                    ShiftKind::Shl => JitShiftOp::Shl,
                    ShiftKind::Shr => JitShiftOp::Shr,
                    ShiftKind::Ushr => JitShiftOp::Ushr,
                },
                pc,
            },
            WirOp::IntToLong { dst, src } => ObjectOp::IntToLong {
                dst: *dst,
                src: *src,
                pc,
            },
            WirOp::Convert {
                dst,
                src,
                kind: ConvKind::LongToInt,
            } => ObjectOp::LongToInt {
                dst: *dst,
                src: *src,
                pc,
            },
            WirOp::Convert { dst, src, kind } => {
                let kind = match kind {
                    ConvKind::IntToFloat => JitConvKind::IntToFloat,
                    ConvKind::IntToDouble => JitConvKind::IntToDouble,
                    ConvKind::LongToFloat => JitConvKind::LongToFloat,
                    ConvKind::LongToDouble => JitConvKind::LongToDouble,
                    ConvKind::FloatToInt => JitConvKind::FloatToInt,
                    ConvKind::FloatToLong => JitConvKind::FloatToLong,
                    ConvKind::FloatToDouble => JitConvKind::FloatToDouble,
                    ConvKind::DoubleToInt => JitConvKind::DoubleToInt,
                    ConvKind::DoubleToLong => JitConvKind::DoubleToLong,
                    ConvKind::DoubleToFloat => JitConvKind::DoubleToFloat,
                    ConvKind::IntToByte => JitConvKind::IntToByte,
                    ConvKind::IntToChar => JitConvKind::IntToChar,
                    ConvKind::IntToShort => JitConvKind::IntToShort,
                    ConvKind::LongToInt => unreachable!(),
                };
                ObjectOp::Convert {
                    dst: *dst,
                    src: *src,
                    kind,
                    pc,
                }
            }
            WirOp::CmpLong { dst, a, b } => ObjectOp::CmpLong {
                dst: *dst,
                a: *a,
                b: *b,
                pc,
            },
            WirOp::ArrayLength { dst, array } => ObjectOp::ArrayLength {
                dst: *dst,
                array: *array,
                pc,
            },
            WirOp::FloatNeg { dst, src } => ObjectOp::FloatNeg {
                dst: *dst,
                src: *src,
                pc,
            },
            WirOp::ArrayGet {
                dst,
                array,
                index,
                elem,
            } => match elem {
                ArrayElem::Wide => ObjectOp::ArrayGetWide {
                    dst: *dst,
                    array: *array,
                    index: *index,
                    pc,
                },
                ArrayElem::Int => ObjectOp::ArrayGetInt {
                    dst: *dst,
                    array: *array,
                    index: *index,
                    pc,
                },
                ArrayElem::Object => ObjectOp::ArrayGetObject {
                    dst: *dst,
                    array: *array,
                    index: *index,
                    pc,
                },
                _ => ObjectOp::ArrayGet {
                    dst: *dst,
                    array: *array,
                    index: *index,
                    pc,
                },
            },
            WirOp::ArraySet {
                array,
                index,
                src,
                elem,
            } => match elem {
                ArrayElem::Int
                    if lookup_verified(*pc_usize, *src).is_some_and(RegType::is_category1_int) =>
                {
                    ObjectOp::ArraySetInt {
                        array: *array,
                        index: *index,
                        src: *src,
                        pc,
                    }
                }
                ArrayElem::Wide if lookup_verified(*pc_usize, *src) == Some(RegType::LongLo) => {
                    ObjectOp::ArraySetLong {
                        array: *array,
                        index: *index,
                        src: *src,
                        pc,
                    }
                }
                ArrayElem::Object => ObjectOp::ArraySetObject {
                    array: *array,
                    index: *index,
                    src: *src,
                    pc,
                },
                _ => ObjectOp::ArraySet {
                    array: *array,
                    index: *index,
                    src: *src,
                    pc,
                },
            },
            WirOp::NewArray {
                dst,
                size,
                type_index,
                ..
            } => ObjectOp::NewArray {
                dst: *dst,
                size: *size,
                type_index: *type_index,
                pc,
            },
            WirOp::FilledNewArray { args, .. } => ObjectOp::FilledNewArray {
                args: args.clone(),
                pc,
            },
            WirOp::FillArrayData { array } => ObjectOp::FillArrayData { array: *array, pc },
            _ => return None,
        });
        i += 1;
    }
    for (op_index, target_pc) in pending_targets {
        let resolved = *op_index_of_pc.get(&target_pc)?;
        match &mut ops[op_index] {
            ObjectOp::Goto { target }
            | ObjectOp::IfCmp { target, .. }
            | ObjectOp::IfCmpInt { target, .. }
            | ObjectOp::IfZero { target, .. }
            | ObjectOp::IfZeroInt { target, .. }
            | ObjectOp::IfZeroRef { target, .. } => *target = resolved,
            _ => return None,
        }
    }
    for (op_index, cases, default_pc) in pending_switches {
        let resolved_default = *op_index_of_pc.get(&default_pc)?;
        let mut resolved_cases = Vec::with_capacity(cases.len());
        for (key, target_pc) in cases {
            resolved_cases.push((key, *op_index_of_pc.get(&target_pc)?));
        }
        match &mut ops[op_index] {
            ObjectOp::Switch {
                cases,
                default_target,
                ..
            } => {
                *cases = resolved_cases;
                *default_target = resolved_default;
            }
            _ => return None,
        }
    }
    Some(ops)
}

pub fn object_codegen_reject_reason(
    wir: &[(usize, WirOp)],
    float_to_bits: &std::collections::HashSet<u32>,
    bits_to_float: &std::collections::HashSet<u32>,
) -> Option<String> {
    let mut intrinsics = HashMap::with_capacity(float_to_bits.len() + bits_to_float.len());
    for &idx in float_to_bits {
        intrinsics.insert(idx, NativeIntrinsic::FloatToRawIntBits);
    }
    for &idx in bits_to_float {
        intrinsics.insert(idx, NativeIntrinsic::FloatIntBitsToFloat);
    }
    object_codegen_reject_reason_with_intrinsics(wir, &intrinsics)
}

pub fn object_codegen_reject_reason_with_intrinsics(
    wir: &[(usize, WirOp)],
    intrinsics: &HashMap<u32, NativeIntrinsic>,
) -> Option<String> {
    let index_of_pc: HashMap<usize, usize> = wir
        .iter()
        .enumerate()
        .map(|(index, (pc, _))| (*pc, index))
        .collect();
    let target = |pc: usize| index_of_pc.get(&pc).copied();

    let mut i = 0;
    while i < wir.len() {
        let (pc, op) = &wir[i];
        if u32::try_from(*pc).is_err() {
            return Some(format!("pc-overflow pc={pc} op={op:?}"));
        }
        let next_op = wir.get(i + 1).map(|(_, o)| o);
        if let Some(consumed) = native_intrinsic_consumes(op, next_op, intrinsics) {
            i += consumed;
            continue;
        }
        let reason = match op {
            WirOp::ConstInt { .. }
            | WirOp::IntNeg { .. }
            | WirOp::IntNot { .. }
            | WirOp::FloatNeg { .. } => None,
            WirOp::StaticGet { ty, .. } => (!(is_int_field(*ty)
                || ty.is_reference()
                || matches!(ty, RegType::LongLo | RegType::DoubleLo)))
            .then(|| format!("unsupported-static-get-type {ty:?}")),
            WirOp::NewInstance { .. }
            | WirOp::ConstString { .. }
            | WirOp::ConstClass { .. }
            | WirOp::InstanceOf { .. }
            | WirOp::Invoke { .. }
            | WirOp::MoveResult { .. }
            | WirOp::Throw { .. }
            | WirOp::ReturnVoid
            | WirOp::LongConst { .. }
            | WirOp::LongNeg { .. }
            | WirOp::LongNot { .. }
            | WirOp::LongShift { .. }
            | WirOp::IntToLong { .. } => None,
            WirOp::IntBinOp { kind, .. } => (!matches!(kind, IntBinKind::Div | IntBinKind::Rem)
                && bin_kind(*kind).is_none())
            .then(|| format!("unsupported-int-bin {kind:?}")),
            WirOp::Move { ty, .. } => (!(is_int_field(*ty)
                || ty.is_reference()
                || matches!(ty, RegType::LongLo | RegType::DoubleLo | RegType::Const64Lo)))
            .then(|| format!("unsupported-move-type {ty:?}")),
            WirOp::FieldGet { ty, .. } => (!(is_int_field(*ty)
                || ty.is_reference()
                || matches!(ty, RegType::LongLo | RegType::DoubleLo)))
            .then(|| format!("unsupported-field-get-type {ty:?}")),
            WirOp::FieldSet { ty, .. } => (!(is_int_field(*ty)
                || ty.is_reference()
                || matches!(ty, RegType::LongLo | RegType::DoubleLo)))
            .then(|| format!("unsupported-field-set-type {ty:?}")),
            WirOp::IntBinLit { kind, .. } => (!matches!(kind, IntBinKind::Div | IntBinKind::Rem)
                && lit_kind(*kind).is_none())
            .then(|| format!("unsupported-int-lit {kind:?}")),
            WirOp::HandlerFieldGet { ty, .. } => (!(is_int_field(*ty)
                || ty.is_reference()
                || matches!(ty, RegType::LongLo | RegType::DoubleLo)))
            .then(|| format!("unsupported-handler-get-type {ty:?}")),
            WirOp::HandlerFieldSet { ty, .. } => (!(is_int_field(*ty)
                || ty.is_reference()
                || matches!(ty, RegType::LongLo | RegType::DoubleLo)))
            .then(|| format!("unsupported-handler-set-type {ty:?}")),
            WirOp::Goto { target: t } => target(*t)
                .is_none()
                .then(|| format!("missing-goto-target {t}")),
            WirOp::IfCmp { target: t, .. } => target(*t)
                .is_none()
                .then(|| format!("missing-if-target {t}")),
            WirOp::IfZero { target: t, .. } => target(*t)
                .is_none()
                .then(|| format!("missing-ifz-target {t}")),
            WirOp::CheckCast { .. }
            | WirOp::CmpLong { .. }
            | WirOp::ArrayLength { .. }
            | WirOp::ArraySet { .. } => None,
            WirOp::Return { ty, .. } => (!(ty.is_reference()
                || is_int_field(*ty)
                || matches!(ty, RegType::LongLo | RegType::DoubleLo | RegType::Const64Lo)))
            .then(|| format!("unsupported-return-type {ty:?}")),
            WirOp::LongBinOp { kind, .. } => matches!(kind, LongBinKind::Div | LongBinKind::Rem)
                .then(|| format!("unsupported-long-bin {kind:?}")),
            WirOp::FloatBinOp { kind, .. } => {
                matches!(kind, FloatBinKind::Rem).then(|| format!("unsupported-float-bin {kind:?}"))
            }
            WirOp::CmpFloat { .. } => None,
            WirOp::Convert {
                kind: ConvKind::LongToInt,
                ..
            } => None,
            WirOp::Convert { kind, .. } => match kind {
                ConvKind::IntToFloat
                | ConvKind::FloatToInt
                | ConvKind::IntToByte
                | ConvKind::IntToChar
                | ConvKind::IntToShort => None,
                _ => Some(format!("unsupported-convert {kind:?}")),
            },
            WirOp::ArrayGet { .. } => None,
            other => Some(format!("unsupported-wir {other:?}")),
        };
        if let Some(reason) = reason {
            return Some(format!("pc={pc} {reason} op={op:?}"));
        }
        i += 1;
    }
    Some("unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dex::DexCodeItem;
    use crate::dex3oat::reg_type::RegType;
    use crate::dex3oat::verifier::{verify_method, ReturnType, VerifierTypes};
    use crate::dex3oat::wir::{lower_method, CallKind, WirResolver};
    use crate::dex_interpreter::{
        interpret_code_with_initial_arguments_in_context, DexExecutionResult, DexInvocation,
        DexInvocationHandler, DexInvocationResult, DexValue,
    };
    use crate::error::{FenestraError, Result};

    struct NoInvoke;
    impl DexInvocationHandler for NoInvoke {
        fn invoke(&mut self, _invocation: DexInvocation) -> Result<DexInvocationResult> {
            Err(FenestraError::new("codegen test invoked nothing"))
        }
    }

    struct Empty;
    impl VerifierTypes for Empty {
        fn field_type(&self, _field_index: u32) -> Option<RegType> {
            None
        }
        fn method_return_type(&self, _method_index: u32) -> Option<ReturnType> {
            None
        }
    }
    impl WirResolver for Empty {
        fn field_slot_and_type(&self, _field_index: u32) -> Option<(u16, RegType)> {
            None
        }
        fn call_kind(&self, _method_index: u32) -> Option<CallKind> {
            None
        }
        fn array_component(&self, _type_index: u32) -> Option<RegType> {
            None
        }
        fn field_type(&self, _field_index: u32) -> Option<RegType> {
            None
        }
    }

    fn code_item(registers_size: u16, ins_size: u16, instructions: Vec<u16>) -> DexCodeItem {
        DexCodeItem {
            registers_size,
            ins_size,
            outs_size: 0,
            tries_size: 0,
            debug_info_offset: 0,
            instructions,
            try_blocks: Vec::new(),
        }
    }

    fn interpreter_int(instructions: &[u16], registers_size: u16, params: &[DexValue]) -> i32 {
        let code = code_item(registers_size, params.len() as u16, instructions.to_vec());
        match interpret_code_with_initial_arguments_in_context(
            &code,
            Some(params),
            &mut NoInvoke,
            0,
        ) {
            Ok(DexExecutionResult::Int(v)) => v,
            Ok(DexExecutionResult::Value(DexValue::Int(v))) => v,
            other => panic!("interpreter did not return an int: {other:?}"),
        }
    }

    fn native_int(instructions: &[u16], registers_size: u16, params: &[i32]) -> i32 {
        let types = vec![RegType::Int32; params.len()];
        let verified = verify_method(instructions, registers_size, &types, &[], &Empty).unwrap();
        let wir = lower_method(instructions, &verified, &Empty).unwrap();
        let compiled = compile_wir(&wir, registers_size).expect("int subset compiles");
        let mut registers = vec![0i32; registers_size as usize];
        let first_param = registers_size as usize - params.len();
        registers[first_param..].copy_from_slice(params);
        compiled.call(&registers)
    }

    // cite: art interpreter.cc#Execute
    #[test]
    fn a_compiled_add_matches_the_interpreter() {
        let instructions = [0x0090u16, 0x0302, 0x000f];
        for (a, b) in [(2, 3), (-5, 9), (i32::MAX, 1), (0, 0)] {
            let native = native_int(&instructions, 4, &[a, b]);
            let interp = interpreter_int(&instructions, 4, &[DexValue::Int(a), DexValue::Int(b)]);
            assert_eq!(native, interp, "add {a}+{b}");
        }
    }

    // cite: art interpreter_switch_impl-inl.h#IF_GE
    #[test]
    fn a_compiled_branch_matches_the_interpreter() {
        let instructions = [0x3235u16, 0x0003, 0x020f, 0x030f];
        for (a, b) in [(2, 3), (5, 1), (7, 7), (-4, -4), (i32::MIN, i32::MAX)] {
            let native = native_int(&instructions, 4, &[a, b]);
            let interp = interpreter_int(&instructions, 4, &[DexValue::Int(a), DexValue::Int(b)]);
            assert_eq!(native, interp, "min {a},{b}");
        }
    }

    // cite: art interpreter_switch_impl-inl.h#ADD_INT_LIT8
    #[test]
    fn a_compiled_literal_op_matches_the_interpreter() {
        let instructions = [0x00d8u16, 0x0701, 0x000f];
        for a in [0i32, 1, -1, 100, i32::MAX] {
            let native = native_int(&instructions, 2, &[a]);
            let interp = interpreter_int(&instructions, 2, &[DexValue::Int(a)]);
            assert_eq!(native, interp, "add-lit {a}");
        }
    }

    // cite: art dex_instruction_list.h#SHR_INT_LIT8, THROW
    #[test]
    fn object_codegen_lowers_lit8_shift_and_throw_bailout() {
        let empty = std::collections::HashSet::new();
        let ops = wir_to_object_ops(
            &[
                (
                    0,
                    WirOp::IntBinLit {
                        dst: 1,
                        src: 0,
                        literal: 33,
                        kind: IntBinKind::Shr,
                    },
                ),
                (1, WirOp::Throw { reg: 0 }),
            ],
            &empty,
            &empty,
        )
        .expect("object ops");
        assert_eq!(
            ops,
            vec![
                ObjectOp::BinOpLit {
                    dst: 1,
                    src: 0,
                    literal: 33,
                    kind: JitLitOp::Shr,
                    pc: 0,
                },
                ObjectOp::Bail { pc: 1 },
            ]
        );
    }

    // cite: art interpreter_switch_impl-inl.h#CMPL_FLOAT
    #[test]
    fn object_codegen_lowers_float_compare() {
        let empty = std::collections::HashSet::new();
        let ops = wir_to_object_ops(
            &[(
                4,
                WirOp::CmpFloat {
                    dst: 0,
                    a: 1,
                    b: 2,
                    bias: CmpBias::Less,
                },
            )],
            &empty,
            &empty,
        )
        .expect("object ops");

        assert_eq!(
            ops,
            vec![ObjectOp::CmpFloat {
                dst: 0,
                a: 1,
                b: 2,
                bias: JitFloatCmpBias::Less,
                pc: 4,
            }]
        );
    }

    // cite: art dex_instruction_list.h#CHECK_CAST
    #[test]
    fn object_codegen_lowers_check_cast_to_runtime_check() {
        let empty = std::collections::HashSet::new();
        let ops = wir_to_object_ops(
            &[(
                9,
                WirOp::CheckCast {
                    reg: 1,
                    type_index: 42,
                },
            )],
            &empty,
            &empty,
        )
        .expect("object ops");

        assert_eq!(
            ops,
            vec![ObjectOp::CheckCast {
                reg: 1,
                type_index: 42,
                pc: 9,
            }]
        );
    }

    // cite: art nterp.cc#NterpGetStaticField
    #[test]
    fn object_codegen_lowers_static_get_to_runtime_guarded_sget() {
        let empty = std::collections::HashSet::new();
        let wir = [(
            5,
            WirOp::StaticGet {
                dst: 0,
                field_index: 7,
                ty: RegType::Int32,
            },
        )];

        assert_eq!(
            wir_to_object_ops(&wir, &empty, &empty),
            Some(vec![ObjectOp::SgetInt {
                dst: 0,
                field_index: 7,
                pc: 5,
            }])
        );
    }

    // cite: art optimizing_compiler.cc#TryCompile
    #[test]
    fn object_codegen_resolves_branch_targets_after_float_bitcast_fusion() {
        let empty = std::collections::HashSet::new();
        let bits_to_float = std::collections::HashSet::from([77u32]);
        let wir = [
            (
                0,
                WirOp::Invoke {
                    kind: crate::dex3oat::wir::CallKind::FrameworkBoundary,
                    dex_kind: crate::dex3oat::wir::InvokeKind::Static,
                    method_index: 77,
                    args: vec![1],
                },
            ),
            (
                3,
                WirOp::MoveResult {
                    dst: 1,
                    ty: RegType::Float,
                },
            ),
            (
                4,
                WirOp::IfZero {
                    a: 0,
                    cmp: IfCmp::Eq,
                    target: 7,
                },
            ),
            (6, WirOp::ConstInt { dst: 2, value: 9 }),
            (
                7,
                WirOp::Move {
                    dst: 3,
                    src: 1,
                    ty: RegType::Float,
                },
            ),
            (
                8,
                WirOp::Return {
                    src: 3,
                    ty: RegType::Float,
                },
            ),
        ];

        let ops = wir_to_object_ops(&wir, &empty, &bits_to_float).expect("object ops");
        assert_eq!(
            ops,
            vec![
                ObjectOp::BitsToFloat {
                    dst: 1,
                    src: 1,
                    pc: 0,
                },
                ObjectOp::IfZero {
                    a: 0,
                    cmp: JitCmp::Eq,
                    target: 3,
                    pc: 4,
                },
                ObjectOp::Const { dst: 2, literal: 9 },
                ObjectOp::Move { dst: 3, src: 1 },
                ObjectOp::Return { src: 3, pc: 8 },
            ]
        );
    }

    // cite: art intrinsics_list.h#INTRINSICS_LIST
    // cite: libcore Integer.java#rotateLeft
    // cite: libcore Long.java#numberOfTrailingZeros
    #[test]
    fn object_codegen_lowers_native_intrinsics_and_preserves_targets() {
        let intrinsics = HashMap::from([
            (1u32, NativeIntrinsic::NoopVoid),
            (2u32, NativeIntrinsic::NullAssert(0)),
            (3u32, NativeIntrinsic::IntRotl),
            (4u32, NativeIntrinsic::LongCtz),
        ]);
        let wir = [
            (
                0,
                WirOp::Invoke {
                    kind: CallKind::FrameworkBoundary,
                    dex_kind: InvokeKind::Direct,
                    method_index: 1,
                    args: vec![0],
                },
            ),
            (
                3,
                WirOp::Invoke {
                    kind: CallKind::AppDirect,
                    dex_kind: InvokeKind::Static,
                    method_index: 2,
                    args: vec![0, 1],
                },
            ),
            (
                6,
                WirOp::Invoke {
                    kind: CallKind::FrameworkBoundary,
                    dex_kind: InvokeKind::Static,
                    method_index: 3,
                    args: vec![2, 3],
                },
            ),
            (
                9,
                WirOp::MoveResult {
                    dst: 2,
                    ty: RegType::Int32,
                },
            ),
            (
                10,
                WirOp::Invoke {
                    kind: CallKind::FrameworkBoundary,
                    dex_kind: InvokeKind::Static,
                    method_index: 4,
                    args: vec![4, 5],
                },
            ),
            (
                13,
                WirOp::MoveResult {
                    dst: 3,
                    ty: RegType::Int32,
                },
            ),
            (14, WirOp::Goto { target: 0 }),
        ];

        let ops = wir_to_object_ops_with_intrinsics(&wir, &intrinsics, None).expect("ops");
        assert_eq!(
            ops,
            vec![
                ObjectOp::CheckNonNull { reg: 0, pc: 3 },
                ObjectOp::IntIntrinsic2 {
                    dst: 2,
                    a: 2,
                    b: 3,
                    kind: JitIntIntrinsic2::Rotl,
                    pc: 6,
                },
                ObjectOp::LongToIntIntrinsic {
                    dst: 3,
                    src: 4,
                    kind: JitLongToIntIntrinsic::Ctz,
                    pc: 10,
                },
                ObjectOp::Goto { target: 0 },
            ]
        );
    }

    // cite: art method_verifier.cc#CodeFlowVerifyInstruction
    #[test]
    fn object_codegen_emits_typed_branches_from_verifier_lines() {
        let intrinsics = HashMap::new();
        let deopt = HashMap::new();
        let lines = vec![
            Some(vec![RegType::Int32, RegType::Reference]),
            None,
            Some(vec![RegType::Int32, RegType::Reference]),
            None,
            Some(vec![RegType::Int32, RegType::Reference]),
        ];
        let wir = [
            (
                0,
                WirOp::IfZero {
                    a: 0,
                    cmp: IfCmp::Eq,
                    target: 4,
                },
            ),
            (
                2,
                WirOp::IfZero {
                    a: 1,
                    cmp: IfCmp::Ne,
                    target: 4,
                },
            ),
            (4, WirOp::ReturnVoid),
        ];

        let ops = wir_to_object_ops_with_intrinsics(&wir, &intrinsics, Some((&lines, &deopt, 2)))
            .expect("ops");
        assert_eq!(
            ops,
            vec![
                ObjectOp::IfZeroInt {
                    a: 0,
                    cmp: JitCmp::Eq,
                    target: 2,
                    pc: 0,
                },
                ObjectOp::IfZeroRef {
                    a: 1,
                    eq: false,
                    target: 2,
                    pc: 2,
                },
                ObjectOp::ReturnVoid,
            ]
        );
    }

    // cite: art interpreter_switch_impl-inl.h#SPUT, FILLED_NEW_ARRAY, FILL_ARRAY_DATA, DIV_LONG, ADD_DOUBLE
    #[test]
    fn object_codegen_lowers_double_sput_filled_array_and_long_div() {
        let intrinsics = HashMap::new();
        let wir = [
            (
                0,
                WirOp::DoubleBinOp {
                    dst: 0,
                    a: 0,
                    b: 2,
                    kind: FloatBinKind::Rem,
                },
            ),
            (
                2,
                WirOp::LongBinOp {
                    dst: 0,
                    a: 0,
                    b: 2,
                    kind: LongBinKind::Div,
                },
            ),
            (
                4,
                WirOp::StaticPut {
                    src: 0,
                    field_index: 7,
                    wide: true,
                },
            ),
            (
                6,
                WirOp::FilledNewArray {
                    type_index: 3,
                    args: vec![4, 5],
                },
            ),
            (
                9,
                WirOp::MoveResult {
                    dst: 4,
                    ty: RegType::Reference,
                },
            ),
            (10, WirOp::FillArrayData { array: 4 }),
            (13, WirOp::ReturnVoid),
        ];

        let ops = wir_to_object_ops_with_intrinsics(&wir, &intrinsics, None).expect("ops");
        assert_eq!(
            ops,
            vec![
                ObjectOp::DoubleBinOp {
                    dst: 0,
                    a: 0,
                    b: 2,
                    kind: JitFloatOp::Rem,
                    pc: 0,
                },
                ObjectOp::LongDivRem {
                    dst: 0,
                    a: 0,
                    b: 2,
                    is_rem: false,
                    pc: 2,
                },
                ObjectOp::SputField {
                    val: 0,
                    field_index: 7,
                    wide: true,
                    pc: 4,
                },
                ObjectOp::FilledNewArray {
                    args: vec![4, 5],
                    pc: 6,
                },
                ObjectOp::MoveResult {
                    dst: 4,
                    wide: false,
                    pc: 9,
                },
                ObjectOp::FillArrayData { array: 4, pc: 10 },
                ObjectOp::ReturnVoid,
            ]
        );
    }

    // cite: art method_verifier.cc#CodeFlowVerifyInstruction
    #[test]
    fn object_codegen_preserves_verified_types_for_inlined_callees() {
        let intrinsics = HashMap::new();
        let outer_lines = vec![Some(vec![RegType::Reference, RegType::Int32])];
        let callee_class: Rc<str> = Rc::from("Lcom/example/Callee;");
        let callee_lines = Rc::new(vec![
            Some(vec![RegType::Int32, RegType::Reference]),
            None,
            Some(vec![RegType::Int32, RegType::Reference]),
        ]);
        let mut inlined_verified = InlinedVerifiedMap::new();
        inlined_verified.insert((9, Rc::clone(&callee_class)), callee_lines);
        let mut deopt = HashMap::new();
        deopt.insert(
            10,
            vec![
                ResumePoint {
                    method_index: 0,
                    declaring_class_descriptor: None,
                    dex_pc: 0,
                    reg_base: 0,
                    reg_count: 2,
                },
                ResumePoint {
                    method_index: 9,
                    declaring_class_descriptor: Some(callee_class),
                    dex_pc: 0,
                    reg_base: 2,
                    reg_count: 2,
                },
            ],
        );
        let wir = [
            (
                10,
                WirOp::IfZero {
                    a: 2,
                    cmp: IfCmp::Eq,
                    target: 12,
                },
            ),
            (12, WirOp::ReturnVoid),
        ];

        let ops = wir_to_object_ops_with_inlined_verified(
            &wir,
            &intrinsics,
            Some((&outer_lines, &deopt, 2)),
            Some(&inlined_verified),
        )
        .expect("ops");
        assert_eq!(
            ops,
            vec![
                ObjectOp::IfZeroInt {
                    a: 2,
                    cmp: JitCmp::Eq,
                    target: 1,
                    pc: 10,
                },
                ObjectOp::ReturnVoid,
            ]
        );
    }
}
