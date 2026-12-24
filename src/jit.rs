use cranelift_codegen::ir::{
    condcodes::FloatCC, types, AbiParam, Block, InstBuilder, MemFlags, StackSlotData, StackSlotKind,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module};
use std::collections::HashMap;

use crate::trace;
pub use crate::vm_abi::DIRECT_CALL_MAX_REGS;
use crate::vm_abi::{
    JitArrayHeader, JitFieldCacheSlot, JitHeapView, JitInvokeCacheSlot, JitInvokeCacheTarget,
    JitObjectHeader, ResumePoint, ARRAY_KIND_INT, ARRAY_KIND_LONG, ARRAY_KIND_NONE,
    ARRAY_KIND_OBJECT, OBJECT_SLOT_MASK,
};

// cite: art dex_instruction_list.h#DEX_INSTRUCTION_LIST
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JitOp {
    Const {
        dst: u16,
        literal: i32,
    },
    Move {
        dst: u16,
        src: u16,
    },
    BinOp {
        dst: u16,
        a: u16,
        b: u16,
        kind: JitBinOp,
    },
    Goto {
        target: usize,
    },
    IfCmp {
        a: u16,
        b: u16,
        cmp: JitCmp,
        target: usize,
    },
    IfZero {
        a: u16,
        cmp: JitCmp,
        target: usize,
    },
    BinOpLit {
        dst: u16,
        src: u16,
        literal: i32,
        kind: JitLitOp,
    },
    UnOp {
        dst: u16,
        src: u16,
        kind: JitUnOp,
    },
    Return {
        src: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitLitOp {
    Add,
    RSub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Ushr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitUnOp {
    Neg,
    Not,
    Abs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitIntIntrinsic1 {
    BitCount,
    Clz,
    Ctz,
    Signum,
    HighestOneBit,
    LowestOneBit,
    BoolHashCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitIntIntrinsic2 {
    Rotl,
    Rotr,
    Min,
    Max,
    Compare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitLongToIntIntrinsic {
    Ctz,
    Clz,
    BitCount,
    HashCode,
    Signum,
    DoubleIsNaN,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitFloatToIntIntrinsic {
    ToIntBits,
    IsNaN,
    IsInfinite,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitFloatUnOp {
    Abs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitDoubleUnOp {
    Floor,
    Ceil,
    Sqrt,
    ToLongBits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitCmp {
    Eq,
    Ne,
    Lt,
    Ge,
    Gt,
    Le,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitBinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Ushr,
}

#[derive(Clone, Copy)]
pub struct CompiledIntegerFn {
    entry: *const u8,
}

impl CompiledIntegerFn {
    pub fn call(&self, registers: &[i32]) -> i32 {
        let func: extern "C" fn(*const i32, usize) -> i32 =
            unsafe { std::mem::transmute(self.entry) };
        func(registers.as_ptr(), registers.len())
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub struct CompiledMethod {
    _module: JITModule,
    entry: *const u8,
}

#[cfg_attr(not(test), allow(dead_code))]
impl CompiledMethod {
    pub fn call(&self, registers: &[i32]) -> i32 {
        CompiledIntegerFn { entry: self.entry }.call(registers)
    }
}

// cite: art jit_code_cache.cc#AddMethod
struct SharedIntCompiler {
    module: JITModule,
    ctx: cranelift_codegen::Context,
    builder_ctx: FunctionBuilderContext,
    next_id: u64,
}

impl SharedIntCompiler {
    fn new() -> Option<Self> {
        let mut flag_builder = settings::builder();
        flag_builder.set("opt_level", "speed").ok()?;
        let isa = cranelift_native::builder()
            .ok()?
            .finish(settings::Flags::new(flag_builder))
            .ok()?;
        let builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        let module = JITModule::new(builder);
        let ctx = module.make_context();
        Some(Self {
            module,
            ctx,
            builder_ctx: FunctionBuilderContext::new(),
            next_id: 0,
        })
    }

    fn compile(&mut self, ops: &[JitOp], register_count: u16) -> Option<CompiledIntegerFn> {
        let id = self.next_id;
        self.next_id += 1;
        let name = format!("jit_int_{id}");
        let entry = define_integer_method(
            &mut self.module,
            &mut self.ctx,
            &mut self.builder_ctx,
            &name,
            ops,
            register_count,
        )?;
        Some(CompiledIntegerFn { entry })
    }
}

// cite: art jit-inl.h#Jit::AddSamples
const HOT_METHOD_THRESHOLD: u32 = 128;

pub fn hot_method_threshold() -> u32 {
    static THRESHOLD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *THRESHOLD.get_or_init(|| {
        std::env::var("WD_JIT_THRESHOLD")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|&value| value > 0)
            .unwrap_or(HOT_METHOD_THRESHOLD)
    })
}

#[cfg(test)]
enum JitEntry {
    Counting(u32),
    Compiled(CompiledIntegerFn),
    Unsupported,
}

#[derive(Default)]
pub struct JitCache {
    shared_int: Option<SharedIntCompiler>,
    blob_compiler: Option<BlobCompiler>,
    code_slabs: CodeSlabAllocator,
    bg: Option<BackgroundObjectCompiler>,
    pending_meta: crate::fxhash::FxHashMap<(usize, u32), CompiledMeta>,
    preloaded:
        crate::fxhash::FxHashMap<(usize, u32), (CompiledObjectFn, std::rc::Rc<CompiledMeta>)>,
    aot_entries: Vec<((usize, u32), CompiledCodeBlob, std::rc::Rc<CompiledMeta>)>,
    aot_dirty: bool,
    record_aot: bool,
    #[cfg(test)]
    entries: crate::fxhash::FxHashMap<(usize, u32), JitEntry>,
    #[cfg(test)]
    object_entries: crate::fxhash::FxHashMap<(usize, u32), ObjectJitEntry>,
}

impl JitCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn compile_integer_now(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        register_count: u16,
    ) -> Option<CompiledIntegerFn> {
        if self.shared_int.is_none() {
            self.shared_int = SharedIntCompiler::new();
        }
        let compiled = decode_integer_subset(instructions)
            .and_then(|ops| self.shared_int.as_mut()?.compile(&ops, register_count))?;
        trace::event(
            "jit",
            format!(
                "compiled method dex={dex_file_index} offset={code_offset} registers={register_count}"
            ),
        );
        Some(compiled)
    }

    #[cfg(test)]
    pub fn resolve_or_compile_integer(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        register_count: u16,
    ) -> Option<CompiledIntegerFn> {
        let key = (dex_file_index, code_offset);
        match self.entries.get_mut(&key) {
            Some(JitEntry::Compiled(compiled)) => Some(*compiled),
            Some(JitEntry::Unsupported) => None,
            Some(JitEntry::Counting(count)) => {
                *count += 1;
                if *count < hot_method_threshold() {
                    return None;
                }
                if self.shared_int.is_none() {
                    self.shared_int = SharedIntCompiler::new();
                }
                let compiled = decode_integer_subset(instructions)
                    .and_then(|ops| self.shared_int.as_mut()?.compile(&ops, register_count));
                match compiled {
                    Some(compiled) => {
                        trace::event(
                            "jit",
                            format!(
                                "compiled method dex={dex_file_index} offset={code_offset} registers={register_count}"
                            ),
                        );
                        self.entries.insert(key, JitEntry::Compiled(compiled));
                        Some(compiled)
                    }
                    None => {
                        self.entries.insert(key, JitEntry::Unsupported);
                        None
                    }
                }
            }
            None => {
                self.entries.insert(key, JitEntry::Counting(1));
                None
            }
        }
    }

    #[cfg(test)]
    pub fn run(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        register_count: u16,
        registers: &[i32],
    ) -> Option<i32> {
        self.resolve_or_compile_integer(dex_file_index, code_offset, instructions, register_count)
            .map(|compiled| compiled.call(registers))
    }
}

// cite: art dex_instruction_list.h#DEX_INSTRUCTION_LIST
pub fn decode_integer_subset(instructions: &[u16]) -> Option<Vec<JitOp>> {
    let mut ops = Vec::new();
    let mut op_start_unit = Vec::new();
    let mut pending_targets: Vec<(usize, usize)> = Vec::new();
    let mut pc = 0usize;
    while pc < instructions.len() {
        let insn = instructions[pc];
        let opcode = (insn & 0x00ff) as u8;
        op_start_unit.push(pc);
        match opcode {
            0x12 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let literal = sign_extend_4(((insn >> 12) & 0x0f) as u8);
                ops.push(JitOp::Const { dst, literal });
                pc += 1;
            }
            0x13 => {
                let dst = u16::from((insn >> 8) as u8);
                let literal = i32::from(*instructions.get(pc + 1)? as i16);
                ops.push(JitOp::Const { dst, literal });
                pc += 2;
            }
            0x14 => {
                let dst = u16::from((insn >> 8) as u8);
                let low = u32::from(*instructions.get(pc + 1)?);
                let high = u32::from(*instructions.get(pc + 2)?);
                let literal = (low | (high << 16)) as i32;
                ops.push(JitOp::Const { dst, literal });
                pc += 3;
            }
            0x15 => {
                let dst = u16::from((insn >> 8) as u8);
                let literal = (i32::from(*instructions.get(pc + 1)? as i16)) << 16;
                ops.push(JitOp::Const { dst, literal });
                pc += 2;
            }
            0x01 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let src = u16::from((insn >> 12) & 0x0f);
                ops.push(JitOp::Move { dst, src });
                pc += 1;
            }
            0x90 | 0x91 | 0x92 | 0x95 | 0x96 | 0x97 | 0x98 | 0x99 | 0x9a => {
                let dst = u16::from((insn >> 8) as u8);
                let regs = *instructions.get(pc + 1)?;
                let a = regs & 0x00ff;
                let b = regs >> 8;
                let kind = int_binop_kind(opcode)?;
                ops.push(JitOp::BinOp { dst, a, b, kind });
                pc += 2;
            }
            0x28 => {
                let offset = (insn >> 8) as u8 as i8 as isize;
                let target = pc.checked_add_signed(offset)?;
                pending_targets.push((ops.len(), target));
                ops.push(JitOp::Goto { target: 0 });
                pc += 1;
            }
            0x32..=0x37 => {
                let a = u16::from((insn >> 8) & 0x0f);
                let b = u16::from((insn >> 12) & 0x0f);
                let offset = *instructions.get(pc + 1)? as i16 as isize;
                let target = pc.checked_add_signed(offset)?;
                let cmp = compare_branch_cmp(opcode)?;
                pending_targets.push((ops.len(), target));
                ops.push(JitOp::IfCmp {
                    a,
                    b,
                    cmp,
                    target: 0,
                });
                pc += 2;
            }
            0x38..=0x3d => {
                let a = u16::from((insn >> 8) as u8);
                let offset = *instructions.get(pc + 1)? as i16 as isize;
                let target = pc.checked_add_signed(offset)?;
                let cmp = zero_branch_cmp(opcode)?;
                pending_targets.push((ops.len(), target));
                ops.push(JitOp::IfZero { a, cmp, target: 0 });
                pc += 2;
            }
            0xb0 | 0xb1 | 0xb2 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let b = u16::from((insn >> 12) & 0x0f);
                let kind = match opcode {
                    0xb0 => JitBinOp::Add,
                    0xb1 => JitBinOp::Sub,
                    _ => JitBinOp::Mul,
                };
                ops.push(JitOp::BinOp {
                    dst,
                    a: dst,
                    b,
                    kind,
                });
                pc += 1;
            }
            0xd0 | 0xd1 | 0xd2 | 0xd5 | 0xd6 | 0xd7 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let src = u16::from((insn >> 12) & 0x0f);
                let literal = i32::from(*instructions.get(pc + 1)? as i16);
                let kind = int_lit_kind(opcode, 0xd0)?;
                ops.push(JitOp::BinOpLit {
                    dst,
                    src,
                    literal,
                    kind,
                });
                pc += 2;
            }
            // cite: art dex_instruction_list.h#ADD_INT_LIT8, SHL_INT_LIT8, SHR_INT_LIT8, USHR_INT_LIT8
            0xd8 | 0xd9 | 0xda | 0xdd | 0xde | 0xdf | 0xe0 | 0xe1 | 0xe2 => {
                let dst = u16::from((insn >> 8) as u8);
                let source_and_literal = *instructions.get(pc + 1)?;
                let src = source_and_literal & 0x00ff;
                let literal = i32::from((source_and_literal >> 8) as u8 as i8);
                let kind = int_lit_kind(opcode, 0xd8)?;
                ops.push(JitOp::BinOpLit {
                    dst,
                    src,
                    literal,
                    kind,
                });
                pc += 2;
            }
            0x7b | 0x7c => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let src = u16::from((insn >> 12) & 0x0f);
                let kind = if opcode == 0x7b {
                    JitUnOp::Neg
                } else {
                    JitUnOp::Not
                };
                ops.push(JitOp::UnOp { dst, src, kind });
                pc += 1;
            }
            0x0f => {
                let src = u16::from((insn >> 8) as u8);
                ops.push(JitOp::Return { src });
                pc += 1;
            }
            other => {
                trace::event("jit-reject", format!("opcode 0x{other:02x}"));
                return None;
            }
        }
    }

    let unit_to_op: HashMap<usize, usize> = op_start_unit
        .iter()
        .enumerate()
        .map(|(op_index, unit)| (*unit, op_index))
        .collect();
    for (op_index, target_unit) in pending_targets {
        let resolved = *unit_to_op.get(&target_unit)?;
        match &mut ops[op_index] {
            JitOp::Goto { target } | JitOp::IfCmp { target, .. } | JitOp::IfZero { target, .. } => {
                *target = resolved
            }
            _ => return None,
        }
    }

    Some(ops)
}

// cite: art dex_instruction_list.h#ADD_INT_LIT16, ADD_INT_LIT8, SHL_INT_LIT8, SHR_INT_LIT8, USHR_INT_LIT8
fn int_lit_kind(opcode: u8, base: u8) -> Option<JitLitOp> {
    Some(match opcode.checked_sub(base)? {
        0 => JitLitOp::Add,
        1 => JitLitOp::RSub,
        2 => JitLitOp::Mul,
        5 => JitLitOp::And,
        6 => JitLitOp::Or,
        7 => JitLitOp::Xor,
        8 if base == 0xd8 => JitLitOp::Shl,
        9 if base == 0xd8 => JitLitOp::Shr,
        10 if base == 0xd8 => JitLitOp::Ushr,
        _ => return None,
    })
}

fn int_binop_kind(opcode: u8) -> Option<JitBinOp> {
    Some(match opcode {
        0x90 => JitBinOp::Add,
        0x91 => JitBinOp::Sub,
        0x92 => JitBinOp::Mul,
        0x95 => JitBinOp::And,
        0x96 => JitBinOp::Or,
        0x97 => JitBinOp::Xor,
        0x98 => JitBinOp::Shl,
        0x99 => JitBinOp::Shr,
        0x9a => JitBinOp::Ushr,
        _ => return None,
    })
}

fn compare_branch_cmp(opcode: u8) -> Option<JitCmp> {
    Some(match opcode {
        0x32 => JitCmp::Eq,
        0x33 => JitCmp::Ne,
        0x34 => JitCmp::Lt,
        0x35 => JitCmp::Ge,
        0x36 => JitCmp::Gt,
        0x37 => JitCmp::Le,
        _ => return None,
    })
}

fn zero_branch_cmp(opcode: u8) -> Option<JitCmp> {
    Some(match opcode {
        0x38 => JitCmp::Eq,
        0x39 => JitCmp::Ne,
        0x3a => JitCmp::Lt,
        0x3b => JitCmp::Ge,
        0x3c => JitCmp::Gt,
        0x3d => JitCmp::Le,
        _ => return None,
    })
}

fn sign_extend_4(value: u8) -> i32 {
    let value = i32::from(value & 0x0f);
    if value & 0x08 != 0 {
        value - 16
    } else {
        value
    }
}

pub fn compile(ops: &[JitOp], register_count: u16) -> Option<CompiledMethod> {
    let mut flag_builder = settings::builder();
    flag_builder.set("opt_level", "speed").ok()?;
    let isa_builder = cranelift_native::builder().ok()?;
    let isa = isa_builder
        .finish(settings::Flags::new(flag_builder))
        .ok()?;

    let builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
    let mut module = JITModule::new(builder);
    let mut ctx = module.make_context();
    let mut builder_ctx = FunctionBuilderContext::new();
    let entry = define_integer_method(
        &mut module,
        &mut ctx,
        &mut builder_ctx,
        "jit_method",
        ops,
        register_count,
    )?;
    Some(CompiledMethod {
        _module: module,
        entry,
    })
}

fn define_integer_method(
    module: &mut JITModule,
    ctx: &mut cranelift_codegen::Context,
    builder_ctx: &mut FunctionBuilderContext,
    name: &str,
    ops: &[JitOp],
    register_count: u16,
) -> Option<*const u8> {
    if ops.is_empty() || register_count == 0 {
        return None;
    }
    for op in ops {
        let ok = match op {
            JitOp::Const { dst, .. } => *dst < register_count,
            JitOp::Move { dst, src } => *dst < register_count && *src < register_count,
            JitOp::BinOp { dst, a, b, .. } => {
                *dst < register_count && *a < register_count && *b < register_count
            }
            JitOp::Return { src } => *src < register_count,
            JitOp::Goto { target } => *target < ops.len(),
            JitOp::IfCmp { a, b, target, .. } => {
                *a < register_count && *b < register_count && *target < ops.len()
            }
            JitOp::IfZero { a, target, .. } => *a < register_count && *target < ops.len(),
            JitOp::BinOpLit { dst, src, .. } => *dst < register_count && *src < register_count,
            JitOp::UnOp { dst, src, .. } => *dst < register_count && *src < register_count,
        };
        if !ok {
            return None;
        }
    }

    let mut is_leader = vec![false; ops.len()];
    is_leader[0] = true;
    for (index, op) in ops.iter().enumerate() {
        match op {
            JitOp::Goto { target } => {
                is_leader[*target] = true;
                if index + 1 < ops.len() {
                    is_leader[index + 1] = true;
                }
            }
            JitOp::IfCmp { target, .. } | JitOp::IfZero { target, .. } => {
                is_leader[*target] = true;
                if index + 1 < ops.len() {
                    is_leader[index + 1] = true;
                }
            }
            _ => {}
        }
    }

    module.clear_context(ctx);
    let ptr = module.target_config().pointer_type();
    ctx.func.signature.params.push(AbiParam::new(ptr));
    ctx.func.signature.params.push(AbiParam::new(ptr));
    ctx.func.signature.returns.push(AbiParam::new(types::I32));

    let mut fb = FunctionBuilder::new(&mut ctx.func, builder_ctx);

    let vars: Vec<Variable> = (0..register_count)
        .map(|_| fb.declare_var(types::I32))
        .collect();

    let mut op_block: HashMap<usize, Block> = HashMap::new();
    for (index, leader) in is_leader.iter().enumerate() {
        if *leader {
            op_block.insert(index, fb.create_block());
        }
    }

    let entry = fb.create_block();
    fb.append_block_params_for_function_params(entry);
    fb.switch_to_block(entry);
    fb.seal_block(entry);
    let registers_ptr = fb.block_params(entry)[0];
    for (index, var) in vars.iter().enumerate() {
        let offset = i32::try_from(index * 4).ok()?;
        let value = fb.ins().load(
            types::I32,
            cranelift_codegen::ir::MemFlags::trusted(),
            registers_ptr,
            offset,
        );
        fb.def_var(*var, value);
    }
    fb.ins().jump(op_block[&0], &[]);

    let reg = |i: u16| vars[usize::from(i)];

    let mut current_terminated = true;
    for (index, op) in ops.iter().enumerate() {
        if let Some(block) = op_block.get(&index) {
            if !current_terminated {
                fb.ins().jump(*block, &[]);
            }
            fb.switch_to_block(*block);
            current_terminated = false;
        }

        match op {
            JitOp::Const { dst, literal } => {
                let value = fb.ins().iconst(types::I32, i64::from(*literal));
                fb.def_var(reg(*dst), value);
            }
            JitOp::Move { dst, src } => {
                let value = fb.use_var(reg(*src));
                fb.def_var(reg(*dst), value);
            }
            JitOp::BinOp { dst, a, b, kind } => {
                let lhs = fb.use_var(reg(*a));
                let rhs = fb.use_var(reg(*b));
                let value = match kind {
                    JitBinOp::Add => fb.ins().iadd(lhs, rhs),
                    JitBinOp::Sub => fb.ins().isub(lhs, rhs),
                    JitBinOp::Mul => fb.ins().imul(lhs, rhs),
                    JitBinOp::And => fb.ins().band(lhs, rhs),
                    JitBinOp::Or => fb.ins().bor(lhs, rhs),
                    JitBinOp::Xor => fb.ins().bxor(lhs, rhs),
                    JitBinOp::Shl | JitBinOp::Shr | JitBinOp::Ushr => {
                        let mask = fb.ins().iconst(types::I32, 0x1f);
                        let amount = fb.ins().band(rhs, mask);
                        match kind {
                            JitBinOp::Shl => fb.ins().ishl(lhs, amount),
                            JitBinOp::Shr => fb.ins().sshr(lhs, amount),
                            _ => fb.ins().ushr(lhs, amount),
                        }
                    }
                };
                fb.def_var(reg(*dst), value);
            }
            JitOp::Goto { target } => {
                fb.ins().jump(op_block[target], &[]);
                current_terminated = true;
            }
            JitOp::IfCmp { a, b, cmp, target } => {
                let lhs = fb.use_var(reg(*a));
                let rhs = fb.use_var(reg(*b));
                let cond = fb.ins().icmp(int_cc(*cmp), lhs, rhs);
                let fallthrough = op_block.get(&(index + 1))?;
                fb.ins()
                    .brif(cond, op_block[target], &[], *fallthrough, &[]);
                current_terminated = true;
            }
            JitOp::IfZero { a, cmp, target } => {
                let lhs = fb.use_var(reg(*a));
                let zero = fb.ins().iconst(types::I32, 0);
                let cond = fb.ins().icmp(int_cc(*cmp), lhs, zero);
                let fallthrough = op_block.get(&(index + 1))?;
                fb.ins()
                    .brif(cond, op_block[target], &[], *fallthrough, &[]);
                current_terminated = true;
            }
            JitOp::BinOpLit {
                dst,
                src,
                literal,
                kind,
            } => {
                let lhs = fb.use_var(reg(*src));
                let lit = fb.ins().iconst(types::I32, i64::from(*literal));
                let value = match kind {
                    JitLitOp::Add => fb.ins().iadd(lhs, lit),
                    JitLitOp::RSub => fb.ins().isub(lit, lhs),
                    JitLitOp::Mul => fb.ins().imul(lhs, lit),
                    JitLitOp::And => fb.ins().band(lhs, lit),
                    JitLitOp::Or => fb.ins().bor(lhs, lit),
                    JitLitOp::Xor => fb.ins().bxor(lhs, lit),
                    JitLitOp::Shl => {
                        let amount = fb.ins().iconst(types::I32, i64::from(*literal & 0x1f));
                        fb.ins().ishl(lhs, amount)
                    }
                    JitLitOp::Shr => {
                        let amount = fb.ins().iconst(types::I32, i64::from(*literal & 0x1f));
                        fb.ins().sshr(lhs, amount)
                    }
                    JitLitOp::Ushr => {
                        let amount = fb.ins().iconst(types::I32, i64::from(*literal & 0x1f));
                        fb.ins().ushr(lhs, amount)
                    }
                };
                fb.def_var(reg(*dst), value);
            }
            JitOp::UnOp { dst, src, kind } => {
                let operand = fb.use_var(reg(*src));
                let value = match kind {
                    JitUnOp::Neg => fb.ins().ineg(operand),
                    JitUnOp::Not => fb.ins().bnot(operand),
                    JitUnOp::Abs => fb.ins().iabs(operand),
                };
                fb.def_var(reg(*dst), value);
            }
            JitOp::Return { src } => {
                let value = fb.use_var(reg(*src));
                fb.ins().return_(&[value]);
                current_terminated = true;
            }
        }
    }

    if !current_terminated {
        return None;
    }

    for block in op_block.values() {
        fb.seal_block(*block);
    }
    fb.finalize();

    let func_id = module
        .declare_function(name, Linkage::Export, &ctx.func.signature)
        .ok()?;
    module.define_function(func_id, ctx).ok()?;
    module.clear_context(ctx);
    module.finalize_definitions().ok()?;

    Some(module.get_finalized_function(func_id))
}

fn int_cc(cmp: JitCmp) -> cranelift_codegen::ir::condcodes::IntCC {
    use cranelift_codegen::ir::condcodes::IntCC;
    match cmp {
        JitCmp::Eq => IntCC::Equal,
        JitCmp::Ne => IntCC::NotEqual,
        JitCmp::Lt => IntCC::SignedLessThan,
        JitCmp::Ge => IntCC::SignedGreaterThanOrEqual,
        JitCmp::Gt => IntCC::SignedGreaterThan,
        JitCmp::Le => IntCC::SignedLessThanOrEqual,
    }
}

#[cfg(test)]
pub struct CompiledTrampolineCall {
    _module: JITModule,
    entry: *const u8,
}

#[cfg(test)]
impl CompiledTrampolineCall {
    pub unsafe fn call(&self, ctx: *mut std::ffi::c_void, arg: i32) -> i32 {
        let func: extern "C" fn(*mut std::ffi::c_void, i32) -> i32 =
            std::mem::transmute(self.entry);
        func(ctx, arg)
    }
}

#[cfg(test)]
pub fn compile_trampoline_call(
    trampoline: extern "C" fn(*mut std::ffi::c_void, i32) -> i32,
) -> Option<CompiledTrampolineCall> {
    let mut flag_builder = settings::builder();
    flag_builder.set("opt_level", "speed").ok()?;
    let isa = cranelift_native::builder()
        .ok()?
        .finish(settings::Flags::new(flag_builder))
        .ok()?;

    let mut builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
    builder.symbol("rt_trampoline", trampoline as *const u8);
    let mut module = JITModule::new(builder);
    let ptr = module.target_config().pointer_type();

    let mut tramp_sig = module.make_signature();
    tramp_sig.params.push(AbiParam::new(ptr));
    tramp_sig.params.push(AbiParam::new(types::I32));
    tramp_sig.returns.push(AbiParam::new(types::I32));
    let tramp_id = module
        .declare_function("rt_trampoline", Linkage::Import, &tramp_sig)
        .ok()?;

    let mut ctx = module.make_context();
    ctx.func.signature.params.push(AbiParam::new(ptr));
    ctx.func.signature.params.push(AbiParam::new(types::I32));
    ctx.func.signature.returns.push(AbiParam::new(types::I32));

    let mut builder_ctx = FunctionBuilderContext::new();
    let mut fb = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
    let tramp_ref = module.declare_func_in_func(tramp_id, fb.func);

    let entry = fb.create_block();
    fb.append_block_params_for_function_params(entry);
    fb.switch_to_block(entry);
    fb.seal_block(entry);
    let ctx_arg = fb.block_params(entry)[0];
    let arg = fb.block_params(entry)[1];
    let call = fb.ins().call(tramp_ref, &[ctx_arg, arg]);
    let result = fb.inst_results(call)[0];
    fb.ins().return_(&[result]);
    fb.finalize();

    let func_id = module
        .declare_function("tramp_entry", Linkage::Export, &ctx.func.signature)
        .ok()?;
    module.define_function(func_id, &mut ctx).ok()?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().ok()?;

    let entry = module.get_finalized_function(func_id);
    Some(CompiledTrampolineCall {
        _module: module,
        entry,
    })
}

#[derive(Clone, Copy)]
pub struct ObjectMethodAbi {
    pub get_int: extern "C" fn(env: *mut std::ffi::c_void, reg: u32, pc: u32) -> i64,
    pub set_int: extern "C" fn(env: *mut std::ffi::c_void, reg: u32, val: i32),
    pub get_long:
        extern "C" fn(env: *mut std::ffi::c_void, reg: u32, pc: u32, status: *mut i32) -> i64,
    pub set_long: extern "C" fn(env: *mut std::ffi::c_void, reg: u32, val: i64),
    pub get_float_bits: extern "C" fn(env: *mut std::ffi::c_void, reg: u32, pc: u32) -> i64,
    pub set_float_bits: extern "C" fn(env: *mut std::ffi::c_void, reg: u32, bits: i32),
    pub iget_int: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        obj: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub aget:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, array: u32, index: u32, pc: u32) -> i32,
    pub move_reg: extern "C" fn(env: *mut std::ffi::c_void, dst: u32, src: u32),
    pub iget_object: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        obj: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub iput_field: extern "C" fn(
        env: *mut std::ffi::c_void,
        val: u32,
        obj: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub iget_long: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        obj: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub array_length:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, array: u32, pc: u32) -> i32,
    pub aput:
        extern "C" fn(env: *mut std::ffi::c_void, array: u32, index: u32, src: u32, pc: u32) -> i32,
    pub check_cast: extern "C" fn(
        env: *mut std::ffi::c_void,
        reg: u32,
        type_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub aget_wide:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, array: u32, index: u32, pc: u32) -> i32,
    pub sget_int: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub sget_object: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub sget_long: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub sput_field:
        extern "C" fn(env: *mut std::ffi::c_void, val: u32, field_index: u32, pc: u32) -> i32,
    pub frem: extern "C" fn(a: f32, b: f32) -> f32,
    pub drem: extern "C" fn(a: f64, b: f64) -> f64,
    pub filled_new_array:
        extern "C" fn(env: *mut std::ffi::c_void, pc: u32, packed_result: u32) -> i32,
    pub fill_array_data: extern "C" fn(env: *mut std::ffi::c_void, array: u32, pc: u32) -> i32,
    pub values_eq: extern "C" fn(env: *mut std::ffi::c_void, a: u32, b: u32, pc: u32) -> i32,
    pub enum_ordinal: extern "C" fn(env: *mut std::ffi::c_void, obj: u32, pc: u32) -> i64,
    pub enum_compare_to:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, a: u32, b: u32, pc: u32) -> i32,
    pub invoke: extern "C" fn(env: *mut std::ffi::c_void, site: u32, packed_result: u32) -> i32,
    pub move_result: extern "C" fn(env: *mut std::ffi::c_void, dst: u32, wide: u32, pc: u32) -> i32,
    pub return_int: extern "C" fn(env: *mut std::ffi::c_void, src: u32, pc: u32) -> i32,
    pub return_void: extern "C" fn(env: *mut std::ffi::c_void),
    pub return_object: extern "C" fn(env: *mut std::ffi::c_void, src: u32),
    pub new_instance:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, type_index: u32, pc: u32) -> i32,
    pub new_array: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        size: u32,
        type_index: u32,
        pc: u32,
    ) -> i32,
    pub const_string:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, string_index: u32, pc: u32) -> i32,
    pub const_class:
        extern "C" fn(env: *mut std::ffi::c_void, dst: u32, type_index: u32, pc: u32) -> i32,
    pub instance_of: extern "C" fn(
        env: *mut std::ffi::c_void,
        dst: u32,
        reg: u32,
        type_index: u32,
        pc: u32,
        site: u32,
    ) -> i32,
    pub bail: extern "C" fn(env: *mut std::ffi::c_void, pc: u32) -> i32,
    pub direct_finish: extern "C" fn(env: *mut std::ffi::c_void, status: i32) -> i32,
    pub take_direct_return: extern "C" fn(
        env: *mut std::ffi::c_void,
        callee_env: *mut std::ffi::c_void,
        packed_result: u32,
        pc: u32,
        d_status: i32,
    ) -> i32,
}

const ABI_SYM_GET_INT: u32 = 0;
const ABI_SYM_SET_INT: u32 = 1;
const ABI_SYM_GET_LONG: u32 = 2;
const ABI_SYM_SET_LONG: u32 = 3;
const ABI_SYM_GET_FLOAT_BITS: u32 = 4;
const ABI_SYM_SET_FLOAT_BITS: u32 = 5;
const ABI_SYM_IGET_INT: u32 = 6;
const ABI_SYM_AGET: u32 = 7;
const ABI_SYM_AGET_WIDE: u32 = 8;
const ABI_SYM_MOVE: u32 = 9;
const ABI_SYM_IGET_OBJECT: u32 = 10;
const ABI_SYM_IGET_LONG: u32 = 11;
const ABI_SYM_ARRAY_LENGTH: u32 = 12;
const ABI_SYM_APUT: u32 = 13;
const ABI_SYM_CHECK_CAST: u32 = 14;
const ABI_SYM_IPUT_FIELD: u32 = 15;
const ABI_SYM_SGET_INT: u32 = 16;
const ABI_SYM_SGET_OBJECT: u32 = 17;
const ABI_SYM_SGET_LONG: u32 = 18;
const ABI_SYM_INVOKE: u32 = 19;
const ABI_SYM_MOVE_RESULT: u32 = 20;
const ABI_SYM_RETURN_INT: u32 = 21;
const ABI_SYM_RETURN_VOID: u32 = 22;
const ABI_SYM_RETURN_OBJECT: u32 = 23;
const ABI_SYM_NEW_INSTANCE: u32 = 24;
const ABI_SYM_CONST_STRING: u32 = 25;
const ABI_SYM_CONST_CLASS: u32 = 26;
const ABI_SYM_INSTANCE_OF: u32 = 27;
const ABI_SYM_BAIL: u32 = 28;
const ABI_SYM_NEW_ARRAY: u32 = 29;
const ABI_SYM_DIRECT_FINISH: u32 = 30;
const ABI_SYM_TAKE_DIRECT_RETURN: u32 = 31;
const ABI_SYM_DIRECT_INVOKE: u32 = 32;
const ABI_SYM_SPUT_FIELD: u32 = 33;
const ABI_SYM_FREM: u32 = 34;
const ABI_SYM_DREM: u32 = 35;
const ABI_SYM_FILLED_NEW_ARRAY: u32 = 36;
const ABI_SYM_FILL_ARRAY_DATA: u32 = 37;
const ABI_SYM_VALUES_EQ: u32 = 38;
const ABI_SYM_ENUM_ORDINAL: u32 = 39;
const ABI_SYM_ENUM_COMPARE_TO: u32 = 40;
const ABI_SYM_COUNT: usize = 41;

impl ObjectMethodAbi {
    fn symbol_table(&self, direct_invoke: *const u8) -> [*const u8; ABI_SYM_COUNT] {
        [
            self.get_int as *const u8,
            self.set_int as *const u8,
            self.get_long as *const u8,
            self.set_long as *const u8,
            self.get_float_bits as *const u8,
            self.set_float_bits as *const u8,
            self.iget_int as *const u8,
            self.aget as *const u8,
            self.aget_wide as *const u8,
            self.move_reg as *const u8,
            self.iget_object as *const u8,
            self.iget_long as *const u8,
            self.array_length as *const u8,
            self.aput as *const u8,
            self.check_cast as *const u8,
            self.iput_field as *const u8,
            self.sget_int as *const u8,
            self.sget_object as *const u8,
            self.sget_long as *const u8,
            self.invoke as *const u8,
            self.move_result as *const u8,
            self.return_int as *const u8,
            self.return_void as *const u8,
            self.return_object as *const u8,
            self.new_instance as *const u8,
            self.const_string as *const u8,
            self.const_class as *const u8,
            self.instance_of as *const u8,
            self.bail as *const u8,
            self.new_array as *const u8,
            self.direct_finish as *const u8,
            self.take_direct_return as *const u8,
            direct_invoke,
            self.sput_field as *const u8,
            self.frem as *const u8,
            self.drem as *const u8,
            self.filled_new_array as *const u8,
            self.fill_array_data as *const u8,
            self.values_eq as *const u8,
            self.enum_ordinal as *const u8,
            self.enum_compare_to as *const u8,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectOp {
    Const {
        dst: u16,
        literal: i32,
    },
    BinOp {
        dst: u16,
        a: u16,
        b: u16,
        kind: JitBinOp,
    },
    BinOpLit {
        dst: u16,
        src: u16,
        literal: i32,
        kind: JitLitOp,
        pc: u32,
    },
    UnOp {
        dst: u16,
        src: u16,
        kind: JitUnOp,
        pc: u32,
    },
    Move {
        dst: u16,
        src: u16,
    },
    MoveInt {
        dst: u16,
        src: u16,
        pc: u32,
    },
    MoveWide {
        dst: u16,
        src: u16,
        pc: u32,
    },
    IntDivRem {
        dst: u16,
        a: u16,
        b: u16,
        is_rem: bool,
        pc: u32,
    },
    IntDivRemLit {
        dst: u16,
        src: u16,
        literal: i32,
        is_rem: bool,
        pc: u32,
    },
    FloatNeg {
        dst: u16,
        src: u16,
        pc: u32,
    },
    IgetInt {
        dst: u16,
        obj: u16,
        field_index: u32,
        pc: u32,
    },
    IgetFloat {
        dst: u16,
        obj: u16,
        field_index: u32,
        pc: u32,
    },
    ArrayGet {
        dst: u16,
        array: u16,
        index: u16,
        pc: u32,
    },
    ArrayGetInt {
        dst: u16,
        array: u16,
        index: u16,
        pc: u32,
    },
    ArrayGetObject {
        dst: u16,
        array: u16,
        index: u16,
        pc: u32,
    },
    ArrayGetWide {
        dst: u16,
        array: u16,
        index: u16,
        pc: u32,
    },
    IgetObject {
        dst: u16,
        obj: u16,
        field_index: u32,
        pc: u32,
    },
    IgetLong {
        dst: u16,
        obj: u16,
        field_index: u32,
        pc: u32,
    },
    ArrayLength {
        dst: u16,
        array: u16,
        pc: u32,
    },
    ArraySet {
        array: u16,
        index: u16,
        src: u16,
        pc: u32,
    },
    ArraySetInt {
        array: u16,
        index: u16,
        src: u16,
        pc: u32,
    },
    ArraySetLong {
        array: u16,
        index: u16,
        src: u16,
        pc: u32,
    },
    ArraySetObject {
        array: u16,
        index: u16,
        src: u16,
        pc: u32,
    },
    CheckCast {
        reg: u16,
        type_index: u32,
        pc: u32,
    },
    CheckNonNull {
        reg: u16,
        pc: u32,
    },
    CmpLong {
        dst: u16,
        a: u16,
        b: u16,
        pc: u32,
    },
    IputField {
        val: u16,
        obj: u16,
        field_index: u32,
        pc: u32,
    },
    IputInt {
        val: u16,
        obj: u16,
        field_index: u32,
        pc: u32,
    },
    SgetInt {
        dst: u16,
        field_index: u32,
        pc: u32,
    },
    SgetFloat {
        dst: u16,
        field_index: u32,
        pc: u32,
    },
    SgetObject {
        dst: u16,
        field_index: u32,
        pc: u32,
    },
    SgetLong {
        dst: u16,
        field_index: u32,
        pc: u32,
    },
    NewInstance {
        dst: u16,
        type_index: u32,
        pc: u32,
    },
    NewArray {
        dst: u16,
        size: u16,
        type_index: u32,
        pc: u32,
    },
    ConstString {
        dst: u16,
        string_index: u32,
        pc: u32,
    },
    ConstClass {
        dst: u16,
        type_index: u32,
        pc: u32,
    },
    InstanceOf {
        dst: u16,
        reg: u16,
        type_index: u32,
        pc: u32,
    },
    Goto {
        target: usize,
    },
    IfCmp {
        a: u16,
        b: u16,
        cmp: JitCmp,
        target: usize,
        pc: u32,
    },
    IfCmpInt {
        a: u16,
        b: u16,
        cmp: JitCmp,
        target: usize,
        pc: u32,
    },
    IfZero {
        a: u16,
        cmp: JitCmp,
        target: usize,
        pc: u32,
    },
    IfZeroInt {
        a: u16,
        cmp: JitCmp,
        target: usize,
        pc: u32,
    },
    IfZeroRef {
        a: u16,
        eq: bool,
        target: usize,
        pc: u32,
    },
    // cite: art dex_instruction_list.h#THROW
    Bail {
        pc: u32,
    },
    Invoke {
        pc: u32,
    },
    MoveResult {
        dst: u16,
        wide: bool,
        pc: u32,
    },
    MoveResultInt {
        dst: u16,
        pc: u32,
    },
    IntIntrinsic1 {
        dst: u16,
        src: u16,
        kind: JitIntIntrinsic1,
        pc: u32,
    },
    IntIntrinsic2 {
        dst: u16,
        a: u16,
        b: u16,
        kind: JitIntIntrinsic2,
        pc: u32,
    },
    LongToIntIntrinsic {
        dst: u16,
        src: u16,
        kind: JitLongToIntIntrinsic,
        pc: u32,
    },
    Return {
        src: u16,
        pc: u32,
    },
    ReturnVoid,
    ReturnObject {
        src: u16,
    },
    LongConst {
        dst: u16,
        value: i64,
    },
    LongBinOp {
        dst: u16,
        a: u16,
        b: u16,
        kind: JitLongBinOp,
    },
    LongShift {
        dst: u16,
        src: u16,
        amount: u16,
        kind: JitShiftOp,
        pc: u32,
    },
    LongUnOp {
        dst: u16,
        src: u16,
        kind: JitUnOp,
        pc: u32,
    },
    IntToLong {
        dst: u16,
        src: u16,
        pc: u32,
    },
    LongToInt {
        dst: u16,
        src: u16,
        pc: u32,
    },
    FloatBits {
        dst: u16,
        src: u16,
        pc: u32,
    },
    BitsToFloat {
        dst: u16,
        src: u16,
        pc: u32,
    },
    FloatBinOp {
        dst: u16,
        a: u16,
        b: u16,
        kind: JitFloatOp,
        pc: u32,
    },
    DoubleBinOp {
        dst: u16,
        a: u16,
        b: u16,
        kind: JitFloatOp,
        pc: u32,
    },
    DoubleNeg {
        dst: u16,
        src: u16,
        pc: u32,
    },
    CmpFloat {
        dst: u16,
        a: u16,
        b: u16,
        bias: JitFloatCmpBias,
        pc: u32,
    },
    CmpDouble {
        dst: u16,
        a: u16,
        b: u16,
        bias: JitFloatCmpBias,
        pc: u32,
    },
    LongDivRem {
        dst: u16,
        a: u16,
        b: u16,
        is_rem: bool,
        pc: u32,
    },
    SputField {
        val: u16,
        field_index: u32,
        wide: bool,
        pc: u32,
    },
    FilledNewArray {
        args: Vec<u16>,
        pc: u32,
    },
    FillArrayData {
        array: u16,
        pc: u32,
    },
    Convert {
        dst: u16,
        src: u16,
        kind: JitConvKind,
        pc: u32,
    },
    FloatToIntIntrinsic {
        dst: u16,
        src: u16,
        kind: JitFloatToIntIntrinsic,
        pc: u32,
    },
    FloatUnOp {
        dst: u16,
        src: u16,
        kind: JitFloatUnOp,
        pc: u32,
    },
    DoubleUnOp {
        dst: u16,
        src: u16,
        kind: JitDoubleUnOp,
        pc: u32,
    },
    LongCmpIntrinsic {
        dst: u16,
        a: u16,
        b: u16,
        unsigned: bool,
        pc: u32,
    },
    EnumOrdinal {
        dst: u16,
        obj: u16,
        pc: u32,
    },
    EnumCompareTo {
        dst: u16,
        a: u16,
        b: u16,
        pc: u32,
    },
    Switch {
        reg: u16,
        cases: Vec<(i32, usize)>,
        default_target: usize,
        pc: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitFloatOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitFloatCmpBias {
    Less,
    Greater,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitConvKind {
    IntToFloat,
    IntToDouble,
    LongToFloat,
    LongToDouble,
    FloatToInt,
    FloatToLong,
    FloatToDouble,
    DoubleToInt,
    DoubleToLong,
    DoubleToFloat,
    IntToByte,
    IntToChar,
    IntToShort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitLongBinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitShiftOp {
    Shl,
    Shr,
    Ushr,
    Rotl,
    Rotr,
}

const REG_TAG_NULL: i64 = 1;
const REG_TAG_INT: i64 = 2;
const REG_TAG_LONG: i64 = 3;
const REG_TAG_FLOAT: i64 = 4;
const REG_TAG_STRING: i64 = 5;
const REG_TAG_OBJECT: i64 = 7;

pub const JIT_STATUS_RETURN_VOID: i32 = 4;
pub const JIT_STATUS_RETURN_PRIM_TAG: i32 = 5;
pub const JIT_STATUS_RETURN_OBJ_TAG: i32 = 6;
pub const JIT_STATUS_DIRECT_BOXED_RETURN: i32 = 8;
pub const JIT_STATUS_DIRECT_ERROR: i32 = 9;
const DIRECT_CALL_MAX_DEPTH: i64 = 64;

#[derive(Clone, Copy)]
pub struct CompiledObjectFn {
    entry: *const u8,
}

impl CompiledObjectFn {
    #[inline]
    pub fn entry_ptr(&self) -> *const u8 {
        self.entry
    }

    pub unsafe fn call_direct(
        &self,
        env: *mut std::ffi::c_void,
        tags_ptr: *mut u8,
        words_ptr: *mut u64,
        heap_ptr: *const JitHeapView,
        field_caches_ptr: *const JitFieldCacheSlot,
        invoke_caches_ptr: *const JitInvokeCacheSlot,
    ) -> i32 {
        let func: extern "C" fn(
            *mut std::ffi::c_void,
            *mut u8,
            *mut u64,
            *const JitHeapView,
            *const JitFieldCacheSlot,
            *const JitInvokeCacheSlot,
        ) -> i32 = std::mem::transmute(self.entry);
        func(
            env,
            tags_ptr,
            words_ptr,
            heap_ptr,
            field_caches_ptr,
            invoke_caches_ptr,
        )
    }
}

fn compute_direct_safe(_ops: &[ObjectOp]) -> u8 {
    1
}

#[cfg(test)]
pub struct CompiledObjectMethod {
    _module: JITModule,
    entry: *const u8,
}

#[cfg(test)]
impl CompiledObjectMethod {
    pub unsafe fn call(&self, env: *mut std::ffi::c_void) -> i32 {
        let func: extern "C" fn(*mut std::ffi::c_void) -> i32 = std::mem::transmute(self.entry);
        func(env)
    }
}
pub const PARAM_KIND_OTHER: u8 = 0;
pub const PARAM_KIND_INT: u8 = 1;
pub const PARAM_KIND_LONG: u8 = 2;

fn object_int_stable_registers(
    ops: &[ObjectOp],
    first_param_reg: u16,
    param_kinds: &[u8],
) -> Vec<bool> {
    let mut max_reg: u16 = 0;
    {
        let mut note = |reg: u16| {
            if reg > max_reg {
                max_reg = reg;
            }
        };
        for op in ops {
            match op {
                ObjectOp::Const { dst, .. } => note(*dst),
                ObjectOp::BinOp { dst, a, b, .. } | ObjectOp::IntIntrinsic2 { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(*b);
                }
                ObjectOp::BinOpLit { dst, src, .. }
                | ObjectOp::UnOp { dst, src, .. }
                | ObjectOp::IntIntrinsic1 { dst, src, .. }
                | ObjectOp::MoveInt { dst, src, .. } => {
                    note(*dst);
                    note(*src);
                }
                ObjectOp::NewInstance { dst, .. }
                | ObjectOp::ConstString { dst, .. }
                | ObjectOp::ConstClass { dst, .. } => note(*dst),
                ObjectOp::NewArray { dst, size, .. } => {
                    note(*dst);
                    note(*size);
                }
                ObjectOp::InstanceOf { dst, reg, .. } => {
                    note(*dst);
                    note(*reg);
                }
                ObjectOp::Move { dst, src } => {
                    note(*dst);
                    note(*src);
                }
                ObjectOp::MoveWide { dst, src, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*src);
                    note(src.saturating_add(1));
                }
                ObjectOp::IntDivRem { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(*b);
                }
                ObjectOp::IntDivRemLit { dst, src, .. } | ObjectOp::FloatNeg { dst, src, .. } => {
                    note(*dst);
                    note(*src);
                }
                ObjectOp::IgetInt { dst, obj, .. }
                | ObjectOp::IgetFloat { dst, obj, .. }
                | ObjectOp::IgetObject { dst, obj, .. } => {
                    note(*dst);
                    note(*obj);
                }
                ObjectOp::IgetLong { dst, obj, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*obj);
                }
                ObjectOp::ArrayLength { dst, array, .. } => {
                    note(*dst);
                    note(*array);
                }
                ObjectOp::ArrayGet {
                    dst, array, index, ..
                }
                | ObjectOp::ArrayGetInt {
                    dst, array, index, ..
                }
                | ObjectOp::ArrayGetObject {
                    dst, array, index, ..
                } => {
                    note(*dst);
                    note(*array);
                    note(*index);
                }
                ObjectOp::ArrayGetWide {
                    dst, array, index, ..
                } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*array);
                    note(*index);
                }
                ObjectOp::ArraySet {
                    array, index, src, ..
                }
                | ObjectOp::ArraySetInt {
                    array, index, src, ..
                }
                | ObjectOp::ArraySetObject {
                    array, index, src, ..
                } => {
                    note(*array);
                    note(*index);
                    note(*src);
                }
                ObjectOp::ArraySetLong {
                    array, index, src, ..
                } => {
                    note(*array);
                    note(*index);
                    note(*src);
                    note(src.saturating_add(1));
                }
                ObjectOp::CheckCast { reg, .. } | ObjectOp::CheckNonNull { reg, .. } => note(*reg),
                ObjectOp::CmpLong { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(a.saturating_add(1));
                    note(*b);
                    note(b.saturating_add(1));
                }
                ObjectOp::IputField { val, obj, .. } | ObjectOp::IputInt { val, obj, .. } => {
                    note(*val);
                    note(*obj);
                }
                ObjectOp::SgetInt { dst, .. }
                | ObjectOp::SgetFloat { dst, .. }
                | ObjectOp::SgetObject { dst, .. } => note(*dst),
                ObjectOp::SgetLong { dst, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                }
                ObjectOp::IfCmp { a, b, .. } | ObjectOp::IfCmpInt { a, b, .. } => {
                    note(*a);
                    note(*b);
                }
                ObjectOp::IfZero { a, .. }
                | ObjectOp::IfZeroInt { a, .. }
                | ObjectOp::IfZeroRef { a, .. } => note(*a),
                ObjectOp::Switch { reg, .. } => note(*reg),
                ObjectOp::MoveResult { dst, wide, .. } => {
                    note(*dst);
                    if *wide {
                        note(dst.saturating_add(1));
                    }
                }
                ObjectOp::MoveResultInt { dst, .. } => note(*dst),
                ObjectOp::Return { src, .. } | ObjectOp::ReturnObject { src } => note(*src),
                ObjectOp::LongConst { dst, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                }
                ObjectOp::LongBinOp { dst, a, b, .. }
                | ObjectOp::LongDivRem { dst, a, b, .. }
                | ObjectOp::DoubleBinOp { dst, a, b, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*a);
                    note(a.saturating_add(1));
                    note(*b);
                    note(b.saturating_add(1));
                }
                ObjectOp::DoubleNeg { dst, src, .. } | ObjectOp::DoubleUnOp { dst, src, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*src);
                    note(src.saturating_add(1));
                }
                ObjectOp::CmpDouble { dst, a, b, .. }
                | ObjectOp::LongCmpIntrinsic { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(a.saturating_add(1));
                    note(*b);
                    note(b.saturating_add(1));
                }
                ObjectOp::FloatToIntIntrinsic { dst, src, .. }
                | ObjectOp::FloatUnOp { dst, src, .. } => {
                    note(*dst);
                    note(*src);
                }
                ObjectOp::EnumOrdinal { dst, obj, .. } => {
                    note(*dst);
                    note(*obj);
                }
                ObjectOp::EnumCompareTo { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(*b);
                }
                ObjectOp::SputField { val, wide, .. } => {
                    note(*val);
                    if *wide {
                        note(val.saturating_add(1));
                    }
                }
                ObjectOp::FilledNewArray { args, .. } => {
                    for &r in args {
                        note(r);
                    }
                }
                ObjectOp::FillArrayData { array, .. } => note(*array),
                ObjectOp::FloatBinOp { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(*b);
                }
                ObjectOp::CmpFloat { dst, a, b, .. } => {
                    note(*dst);
                    note(*a);
                    note(*b);
                }
                ObjectOp::Convert { dst, src, kind, .. } => {
                    note(*dst);
                    note(*src);
                    if matches!(
                        kind,
                        JitConvKind::IntToDouble
                            | JitConvKind::LongToDouble
                            | JitConvKind::FloatToLong
                            | JitConvKind::FloatToDouble
                            | JitConvKind::DoubleToLong
                    ) {
                        note(dst.saturating_add(1));
                    }
                    if matches!(
                        kind,
                        JitConvKind::LongToFloat
                            | JitConvKind::LongToDouble
                            | JitConvKind::DoubleToInt
                            | JitConvKind::DoubleToLong
                            | JitConvKind::DoubleToFloat
                    ) {
                        note(src.saturating_add(1));
                    }
                }
                ObjectOp::LongShift {
                    dst, src, amount, ..
                } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*src);
                    note(src.saturating_add(1));
                    note(*amount);
                }
                ObjectOp::LongUnOp { dst, src, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*src);
                    note(src.saturating_add(1));
                }
                ObjectOp::IntToLong { dst, src, .. } => {
                    note(*dst);
                    note(dst.saturating_add(1));
                    note(*src);
                }
                ObjectOp::LongToInt { dst, src, .. }
                | ObjectOp::LongToIntIntrinsic { dst, src, .. } => {
                    note(*dst);
                    note(*src);
                    note(src.saturating_add(1));
                }
                ObjectOp::FloatBits { dst, src, .. } | ObjectOp::BitsToFloat { dst, src, .. } => {
                    note(*dst);
                    note(*src);
                }
                ObjectOp::Invoke { .. }
                | ObjectOp::Goto { .. }
                | ObjectOp::Bail { .. }
                | ObjectOp::ReturnVoid => {}
            }
        }
    }

    let mut int_use = vec![false; max_reg as usize + 1];
    for op in ops {
        match op {
            ObjectOp::Const { dst, .. }
            | ObjectOp::IgetInt { dst, .. }
            | ObjectOp::ArrayLength { dst, .. }
            | ObjectOp::InstanceOf { dst, .. }
            | ObjectOp::SgetInt { dst, .. }
            | ObjectOp::MoveResultInt { dst, .. }
            | ObjectOp::CmpFloat { dst, .. }
            | ObjectOp::CmpDouble { dst, .. }
            | ObjectOp::CmpLong { dst, .. }
            | ObjectOp::LongCmpIntrinsic { dst, .. }
            | ObjectOp::LongToInt { dst, .. }
            | ObjectOp::LongToIntIntrinsic { dst, .. }
            | ObjectOp::FloatBits { dst, .. }
            | ObjectOp::FloatToIntIntrinsic { dst, .. }
            | ObjectOp::EnumOrdinal { dst, .. }
            | ObjectOp::EnumCompareTo { dst, .. } => int_use[*dst as usize] = true,
            ObjectOp::BinOp { dst, a, b, .. }
            | ObjectOp::IntDivRem { dst, a, b, .. }
            | ObjectOp::IntIntrinsic2 { dst, a, b, .. } => {
                int_use[*dst as usize] = true;
                int_use[*a as usize] = true;
                int_use[*b as usize] = true;
            }
            ObjectOp::ArrayGetInt { dst, index, .. } => {
                int_use[*dst as usize] = true;
                int_use[*index as usize] = true;
            }
            ObjectOp::ArrayGet { index, .. }
            | ObjectOp::ArrayGetObject { index, .. }
            | ObjectOp::ArrayGetWide { index, .. }
            | ObjectOp::ArraySet { index, .. }
            | ObjectOp::ArraySetLong { index, .. }
            | ObjectOp::ArraySetObject { index, .. } => int_use[*index as usize] = true,
            ObjectOp::ArraySetInt { index, src, .. } => {
                int_use[*index as usize] = true;
                int_use[*src as usize] = true;
            }
            ObjectOp::IputInt { val, .. } => int_use[*val as usize] = true,
            ObjectOp::NewArray { size, .. } => int_use[*size as usize] = true,
            ObjectOp::LongShift { amount, .. } => int_use[*amount as usize] = true,
            ObjectOp::IntToLong { src, .. } | ObjectOp::BitsToFloat { src, .. } => {
                int_use[*src as usize] = true;
            }
            ObjectOp::IfCmp { a, b, .. } | ObjectOp::IfCmpInt { a, b, .. } => {
                int_use[*a as usize] = true;
                int_use[*b as usize] = true;
            }
            ObjectOp::IfZero { a, .. } | ObjectOp::IfZeroInt { a, .. } => {
                int_use[*a as usize] = true;
            }
            ObjectOp::Switch { reg, .. } => int_use[*reg as usize] = true,
            ObjectOp::Return { src, .. } => int_use[*src as usize] = true,
            ObjectOp::BinOpLit { dst, src, .. }
            | ObjectOp::IntDivRemLit { dst, src, .. }
            | ObjectOp::UnOp { dst, src, .. }
            | ObjectOp::IntIntrinsic1 { dst, src, .. }
            | ObjectOp::MoveInt { dst, src, .. } => {
                int_use[*dst as usize] = true;
                int_use[*src as usize] = true;
            }
            _ => {}
        }
    }

    let mut disqualified = vec![false; max_reg as usize + 1];
    for op in ops {
        match op {
            ObjectOp::Const { .. }
            | ObjectOp::BinOp { .. }
            | ObjectOp::IntDivRem { .. }
            | ObjectOp::IntDivRemLit { .. }
            | ObjectOp::SgetInt { .. }
            | ObjectOp::IfCmp { .. }
            | ObjectOp::IfCmpInt { .. }
            | ObjectOp::IfZero { .. }
            | ObjectOp::IfZeroInt { .. }
            | ObjectOp::Switch { .. }
            | ObjectOp::Return { .. }
            | ObjectOp::Invoke { .. }
            | ObjectOp::MoveResultInt { .. }
            | ObjectOp::Goto { .. }
            | ObjectOp::Bail { .. }
            | ObjectOp::BinOpLit { .. }
            | ObjectOp::UnOp { .. }
            | ObjectOp::IntIntrinsic1 { .. }
            | ObjectOp::IntIntrinsic2 { .. }
            | ObjectOp::MoveInt { .. }
            | ObjectOp::ReturnVoid => {}
            ObjectOp::IfZeroRef { a, .. } => disqualified[*a as usize] = true,
            ObjectOp::FloatNeg { dst, src, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[*src as usize] = true;
            }
            ObjectOp::MoveWide { dst, src, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
                disqualified[*src as usize] = true;
                disqualified[src.saturating_add(1) as usize] = true;
            }
            ObjectOp::ArrayGetWide { dst, array, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
                disqualified[*array as usize] = true;
            }
            ObjectOp::SgetLong { dst, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
            }
            ObjectOp::IgetInt { obj, .. } | ObjectOp::IputInt { obj, .. } => {
                disqualified[*obj as usize] = true;
            }
            ObjectOp::IgetObject { dst, obj, .. } | ObjectOp::IgetFloat { dst, obj, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[*obj as usize] = true;
            }
            ObjectOp::IgetLong { dst, obj, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
                disqualified[*obj as usize] = true;
            }
            ObjectOp::ArrayLength { array, .. }
            | ObjectOp::ArrayGetInt { array, .. }
            | ObjectOp::ArraySetInt { array, .. } => disqualified[*array as usize] = true,
            ObjectOp::ArrayGet { dst, array, .. } | ObjectOp::ArrayGetObject { dst, array, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[*array as usize] = true;
            }
            ObjectOp::ArraySet { array, src, .. } | ObjectOp::ArraySetObject { array, src, .. } => {
                disqualified[*array as usize] = true;
                disqualified[*src as usize] = true;
            }
            ObjectOp::ArraySetLong { array, src, .. } => {
                disqualified[*array as usize] = true;
                disqualified[*src as usize] = true;
                disqualified[src.saturating_add(1) as usize] = true;
            }
            ObjectOp::CheckCast { reg, .. } | ObjectOp::CheckNonNull { reg, .. } => {
                disqualified[*reg as usize] = true;
            }
            ObjectOp::CmpLong { a, b, .. }
            | ObjectOp::CmpDouble { a, b, .. }
            | ObjectOp::LongCmpIntrinsic { a, b, .. } => {
                disqualified[*a as usize] = true;
                disqualified[a.saturating_add(1) as usize] = true;
                disqualified[*b as usize] = true;
                disqualified[b.saturating_add(1) as usize] = true;
            }
            ObjectOp::EnumOrdinal { obj, .. } => {
                disqualified[*obj as usize] = true;
            }
            ObjectOp::EnumCompareTo { a, b, .. } => {
                disqualified[*a as usize] = true;
                disqualified[*b as usize] = true;
            }
            ObjectOp::IputField { val, obj, .. } => {
                disqualified[*val as usize] = true;
                disqualified[*obj as usize] = true;
            }
            ObjectOp::SputField { val, wide, .. } => {
                if *wide {
                    disqualified[*val as usize] = true;
                    disqualified[val.saturating_add(1) as usize] = true;
                }
            }
            ObjectOp::FilledNewArray { .. } => {}
            ObjectOp::FillArrayData { array, .. } => {
                disqualified[*array as usize] = true;
            }
            ObjectOp::SgetObject { dst, .. }
            | ObjectOp::SgetFloat { dst, .. }
            | ObjectOp::NewInstance { dst, .. }
            | ObjectOp::NewArray { dst, .. }
            | ObjectOp::ConstString { dst, .. }
            | ObjectOp::ConstClass { dst, .. } => disqualified[*dst as usize] = true,
            ObjectOp::InstanceOf { reg, .. } => disqualified[*reg as usize] = true,
            ObjectOp::Move { dst, src } => {
                disqualified[*dst as usize] = true;
                disqualified[*src as usize] = true;
            }
            ObjectOp::MoveResult { dst, wide, .. } => {
                disqualified[*dst as usize] = true;
                if *wide {
                    disqualified[dst.saturating_add(1) as usize] = true;
                }
            }
            ObjectOp::ReturnObject { src } => disqualified[*src as usize] = true,
            ObjectOp::LongConst { dst, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
            }
            ObjectOp::LongBinOp { dst, a, b, .. }
            | ObjectOp::LongDivRem { dst, a, b, .. }
            | ObjectOp::DoubleBinOp { dst, a, b, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
                disqualified[*a as usize] = true;
                disqualified[a.saturating_add(1) as usize] = true;
                disqualified[*b as usize] = true;
                disqualified[b.saturating_add(1) as usize] = true;
            }
            ObjectOp::LongShift { dst, src, .. }
            | ObjectOp::LongUnOp { dst, src, .. }
            | ObjectOp::DoubleNeg { dst, src, .. }
            | ObjectOp::DoubleUnOp { dst, src, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
                disqualified[*src as usize] = true;
                disqualified[src.saturating_add(1) as usize] = true;
            }
            ObjectOp::IntToLong { dst, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[dst.saturating_add(1) as usize] = true;
            }
            ObjectOp::LongToInt { src, .. } | ObjectOp::LongToIntIntrinsic { src, .. } => {
                disqualified[*src as usize] = true;
                disqualified[src.saturating_add(1) as usize] = true;
            }
            ObjectOp::FloatBits { src, .. } | ObjectOp::FloatToIntIntrinsic { src, .. } => {
                disqualified[*src as usize] = true;
            }
            ObjectOp::FloatUnOp { dst, src, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[*src as usize] = true;
            }
            ObjectOp::BitsToFloat { dst, .. } => disqualified[*dst as usize] = true,
            ObjectOp::FloatBinOp { dst, a, b, .. } => {
                disqualified[*dst as usize] = true;
                disqualified[*a as usize] = true;
                disqualified[*b as usize] = true;
            }
            ObjectOp::CmpFloat { a, b, .. } => {
                disqualified[*a as usize] = true;
                disqualified[*b as usize] = true;
            }
            ObjectOp::Convert { dst, src, kind, .. } => match kind {
                JitConvKind::IntToFloat => disqualified[*dst as usize] = true,
                JitConvKind::IntToDouble => {
                    disqualified[*dst as usize] = true;
                    disqualified[dst.saturating_add(1) as usize] = true;
                }
                JitConvKind::LongToFloat | JitConvKind::DoubleToFloat => {
                    disqualified[*dst as usize] = true;
                    disqualified[*src as usize] = true;
                    disqualified[src.saturating_add(1) as usize] = true;
                }
                JitConvKind::LongToDouble | JitConvKind::DoubleToLong => {
                    disqualified[*dst as usize] = true;
                    disqualified[dst.saturating_add(1) as usize] = true;
                    disqualified[*src as usize] = true;
                    disqualified[src.saturating_add(1) as usize] = true;
                }
                JitConvKind::FloatToInt => disqualified[*src as usize] = true,
                JitConvKind::FloatToLong | JitConvKind::FloatToDouble => {
                    disqualified[*dst as usize] = true;
                    disqualified[dst.saturating_add(1) as usize] = true;
                    disqualified[*src as usize] = true;
                }
                JitConvKind::DoubleToInt => {
                    disqualified[*src as usize] = true;
                    disqualified[src.saturating_add(1) as usize] = true;
                }
                JitConvKind::IntToByte | JitConvKind::IntToChar | JitConvKind::IntToShort => {}
            },
        }
    }

    (0..=max_reg as usize)
        .map(|reg| {
            let r = reg as u16;
            let allowed = if r < first_param_reg {
                true
            } else {
                param_kinds.get((r - first_param_reg) as usize).copied() == Some(PARAM_KIND_INT)
            };
            int_use[reg] && !disqualified[reg] && allowed
        })
        .collect()
}

fn object_long_stable_registers(
    ops: &[ObjectOp],
    int_stable: &[bool],
    first_param_reg: u16,
    param_kinds: &[u8],
) -> Vec<bool> {
    let mut is_long = vec![false; int_stable.len()];
    let mut has_non_long_touch = vec![false; int_stable.len()];
    let note_long = |registers: &mut [bool], reg: u16| {
        if let Some(slot) = registers.get_mut(reg as usize) {
            *slot = true;
        }
    };
    let note_non_long = |registers: &mut [bool], reg: u16| {
        if let Some(slot) = registers.get_mut(reg as usize) {
            *slot = true;
        }
    };
    for op in ops {
        match op {
            ObjectOp::Const { dst, .. } => note_non_long(&mut has_non_long_touch, *dst),
            ObjectOp::BinOp { dst, a, b, .. }
            | ObjectOp::IntDivRem { dst, a, b, .. }
            | ObjectOp::IntIntrinsic2 { dst, a, b, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *a);
                note_non_long(&mut has_non_long_touch, *b);
            }
            ObjectOp::BinOpLit { dst, src, .. }
            | ObjectOp::IntDivRemLit { dst, src, .. }
            | ObjectOp::UnOp { dst, src, .. }
            | ObjectOp::IntIntrinsic1 { dst, src, .. }
            | ObjectOp::MoveInt { dst, src, .. }
            | ObjectOp::FloatNeg { dst, src, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *src);
            }
            ObjectOp::NewInstance { dst, .. }
            | ObjectOp::ConstString { dst, .. }
            | ObjectOp::ConstClass { dst, .. }
            | ObjectOp::SgetInt { dst, .. }
            | ObjectOp::SgetFloat { dst, .. }
            | ObjectOp::SgetObject { dst, .. }
            | ObjectOp::MoveResultInt { dst, .. } => note_non_long(&mut has_non_long_touch, *dst),
            ObjectOp::NewArray { dst, size, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *size);
            }
            ObjectOp::SgetLong { dst, .. } => {
                note_long(&mut is_long, *dst);
            }
            ObjectOp::MoveWide { dst, src, .. } => {
                note_long(&mut is_long, *dst);
                note_long(&mut is_long, *src);
            }
            ObjectOp::ArrayGetWide {
                dst, array, index, ..
            } => {
                note_long(&mut is_long, *dst);
                note_non_long(&mut has_non_long_touch, *array);
                note_non_long(&mut has_non_long_touch, *index);
            }
            ObjectOp::InstanceOf { dst, reg, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *reg);
            }
            ObjectOp::Move { dst, src } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *src);
            }
            ObjectOp::IgetInt { dst, obj, .. }
            | ObjectOp::IgetFloat { dst, obj, .. }
            | ObjectOp::IgetObject { dst, obj, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *obj);
            }
            ObjectOp::IgetLong { dst, obj, .. } => {
                note_long(&mut is_long, *dst);
                note_non_long(&mut has_non_long_touch, *obj);
            }
            ObjectOp::ArrayLength { dst, array, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *array);
            }
            ObjectOp::ArrayGet {
                dst, array, index, ..
            }
            | ObjectOp::ArrayGetInt {
                dst, array, index, ..
            }
            | ObjectOp::ArrayGetObject {
                dst, array, index, ..
            } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *array);
                note_non_long(&mut has_non_long_touch, *index);
            }
            ObjectOp::ArraySet {
                array, index, src, ..
            }
            | ObjectOp::ArraySetInt {
                array, index, src, ..
            }
            | ObjectOp::ArraySetObject {
                array, index, src, ..
            } => {
                note_non_long(&mut has_non_long_touch, *array);
                note_non_long(&mut has_non_long_touch, *index);
                note_non_long(&mut has_non_long_touch, *src);
            }
            ObjectOp::ArraySetLong {
                array, index, src, ..
            } => {
                note_non_long(&mut has_non_long_touch, *array);
                note_non_long(&mut has_non_long_touch, *index);
                note_long(&mut is_long, *src);
            }
            ObjectOp::CheckCast { reg, .. } | ObjectOp::CheckNonNull { reg, .. } => {
                note_non_long(&mut has_non_long_touch, *reg);
            }
            ObjectOp::CmpLong { dst, a, b, .. }
            | ObjectOp::CmpDouble { dst, a, b, .. }
            | ObjectOp::LongCmpIntrinsic { dst, a, b, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_long(&mut is_long, *a);
                note_long(&mut is_long, *b);
            }
            ObjectOp::EnumOrdinal { dst, obj, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *obj);
            }
            ObjectOp::EnumCompareTo { dst, a, b, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *a);
                note_non_long(&mut has_non_long_touch, *b);
            }
            ObjectOp::IputField { val, obj, .. } | ObjectOp::IputInt { val, obj, .. } => {
                note_non_long(&mut has_non_long_touch, *val);
                note_non_long(&mut has_non_long_touch, *obj);
            }
            ObjectOp::SputField { val, wide, .. } => {
                if *wide {
                    note_long(&mut is_long, *val);
                } else {
                    note_non_long(&mut has_non_long_touch, *val);
                }
            }
            ObjectOp::FilledNewArray { args, .. } => {
                for &r in args {
                    note_non_long(&mut has_non_long_touch, r);
                }
            }
            ObjectOp::FillArrayData { array, .. } => {
                note_non_long(&mut has_non_long_touch, *array);
            }
            ObjectOp::IfCmp { a, b, .. } | ObjectOp::IfCmpInt { a, b, .. } => {
                note_non_long(&mut has_non_long_touch, *a);
                note_non_long(&mut has_non_long_touch, *b);
            }
            ObjectOp::IfZero { a, .. }
            | ObjectOp::IfZeroInt { a, .. }
            | ObjectOp::IfZeroRef { a, .. } => note_non_long(&mut has_non_long_touch, *a),
            ObjectOp::Switch { reg, .. } => note_non_long(&mut has_non_long_touch, *reg),
            ObjectOp::MoveResult { dst, wide, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                if *wide {
                    note_non_long(&mut has_non_long_touch, dst.saturating_add(1));
                }
            }
            ObjectOp::ReturnObject { src } => note_non_long(&mut has_non_long_touch, *src),
            ObjectOp::LongConst { dst, .. } => {
                note_long(&mut is_long, *dst);
            }
            ObjectOp::LongBinOp { dst, a, b, .. }
            | ObjectOp::LongDivRem { dst, a, b, .. }
            | ObjectOp::DoubleBinOp { dst, a, b, .. } => {
                note_long(&mut is_long, *dst);
                note_long(&mut is_long, *a);
                note_long(&mut is_long, *b);
            }
            ObjectOp::LongShift {
                dst, src, amount, ..
            } => {
                note_long(&mut is_long, *dst);
                note_long(&mut is_long, *src);
                note_non_long(&mut has_non_long_touch, *amount);
            }
            ObjectOp::LongUnOp { dst, src, .. }
            | ObjectOp::DoubleNeg { dst, src, .. }
            | ObjectOp::DoubleUnOp { dst, src, .. } => {
                note_long(&mut is_long, *dst);
                note_long(&mut is_long, *src);
            }
            ObjectOp::IntToLong { dst, src, .. } => {
                note_long(&mut is_long, *dst);
                note_non_long(&mut has_non_long_touch, *src);
            }
            ObjectOp::LongToInt { dst, src, .. }
            | ObjectOp::LongToIntIntrinsic { dst, src, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_long(&mut is_long, *src);
            }
            ObjectOp::FloatBits { dst, src, .. }
            | ObjectOp::FloatToIntIntrinsic { dst, src, .. }
            | ObjectOp::FloatUnOp { dst, src, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *src);
            }
            ObjectOp::BitsToFloat { dst, src, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *src);
            }
            ObjectOp::FloatBinOp { dst, a, b, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *a);
                note_non_long(&mut has_non_long_touch, *b);
            }
            ObjectOp::CmpFloat { dst, a, b, .. } => {
                note_non_long(&mut has_non_long_touch, *dst);
                note_non_long(&mut has_non_long_touch, *a);
                note_non_long(&mut has_non_long_touch, *b);
            }
            ObjectOp::Convert { dst, src, kind, .. } => match kind {
                JitConvKind::IntToDouble
                | JitConvKind::FloatToLong
                | JitConvKind::FloatToDouble => {
                    note_long(&mut is_long, *dst);
                    note_non_long(&mut has_non_long_touch, *src);
                }
                JitConvKind::LongToDouble | JitConvKind::DoubleToLong => {
                    note_long(&mut is_long, *dst);
                    note_long(&mut is_long, *src);
                }
                JitConvKind::LongToFloat
                | JitConvKind::DoubleToInt
                | JitConvKind::DoubleToFloat => {
                    note_non_long(&mut has_non_long_touch, *dst);
                    note_long(&mut is_long, *src);
                }
                JitConvKind::IntToFloat
                | JitConvKind::FloatToInt
                | JitConvKind::IntToByte
                | JitConvKind::IntToChar
                | JitConvKind::IntToShort => {
                    note_non_long(&mut has_non_long_touch, *dst);
                    note_non_long(&mut has_non_long_touch, *src);
                }
            },
            ObjectOp::Return { .. }
            | ObjectOp::Invoke { .. }
            | ObjectOp::Goto { .. }
            | ObjectOp::Bail { .. }
            | ObjectOp::ReturnVoid => {}
        }
    }
    (0..int_stable.len())
        .map(|reg| {
            let hi = reg + 1;
            let allowed = if (hi as u16) < first_param_reg {
                true
            } else if (reg as u16) >= first_param_reg {
                param_kinds
                    .get((reg as u16 - first_param_reg) as usize)
                    .copied()
                    == Some(PARAM_KIND_LONG)
            } else {
                false
            };
            hi < int_stable.len()
                && is_long[reg]
                && !has_non_long_touch[reg]
                && !int_stable[reg]
                && !is_long[hi]
                && !has_non_long_touch[hi]
                && !int_stable[hi]
                && allowed
        })
        .collect()
}

#[derive(Debug, Clone)]
struct SendInvoke {
    pc: u32,
    argument_registers: crate::dex_interpreter::DexInvocationRegisters,
    can_direct_call: bool,
}

impl From<&CompiledInvoke> for SendInvoke {
    fn from(invoke: &CompiledInvoke) -> Self {
        Self {
            pc: invoke.pc,
            argument_registers: invoke.argument_registers.clone(),
            can_direct_call: invoke.can_direct_call,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodeRelocKind {
    Abs8 = 1,
    Abs4 = 2,
    X86PcRel4 = 3,
    Arm64Call = 4,
    Aarch64AdrPrelPgHi21 = 5,
    Aarch64AddAbsLo12Nc = 6,
}

impl CodeRelocKind {
    fn from_cranelift(reloc: cranelift_codegen::binemit::Reloc) -> Option<Self> {
        use cranelift_codegen::binemit::Reloc;
        match reloc {
            Reloc::Abs8 => Some(Self::Abs8),
            Reloc::Abs4 => Some(Self::Abs4),
            Reloc::X86PCRel4 | Reloc::X86CallPCRel4 => Some(Self::X86PcRel4),
            Reloc::Arm64Call => Some(Self::Arm64Call),
            Reloc::Aarch64AdrPrelPgHi21 => Some(Self::Aarch64AdrPrelPgHi21),
            Reloc::Aarch64AddAbsLo12Nc => Some(Self::Aarch64AddAbsLo12Nc),
            _ => None,
        }
    }

    fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Abs8),
            2 => Some(Self::Abs4),
            3 => Some(Self::X86PcRel4),
            4 => Some(Self::Arm64Call),
            5 => Some(Self::Aarch64AdrPrelPgHi21),
            6 => Some(Self::Aarch64AddAbsLo12Nc),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelocTargetKind {
    AbiSym(u16),
    SelfOffset(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CodeReloc {
    offset: u32,
    kind: CodeRelocKind,
    target: RelocTargetKind,
    addend: i64,
}

#[derive(Debug, Clone)]
struct CompiledCodeBlob {
    code: Vec<u8>,
    relocs: Vec<CodeReloc>,
    min_regs: u16,
    field_sites: usize,
    direct_safe: u8,
}

// cite: art jit_memory_region.cc#AllocateCode
struct CodeSlab {
    ptr: *mut u8,
    len: usize,
}

impl Drop for CodeSlab {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.len != 0 {
            unsafe {
                release_code_pages(self.ptr, self.len);
            }
        }
    }
}

#[cfg(unix)]
fn host_page_size() -> usize {
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if size > 0 {
        size as usize
    } else {
        4096
    }
}

#[cfg(windows)]
fn host_page_size() -> usize {
    use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
    let mut info = unsafe { std::mem::zeroed::<SYSTEM_INFO>() };
    unsafe { GetSystemInfo(&mut info) };
    if info.dwPageSize > 0 {
        info.dwPageSize as usize
    } else {
        4096
    }
}

#[cfg(unix)]
fn reserve_writable_code_pages(len: usize) -> Option<*mut u8> {
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if ptr == libc::MAP_FAILED || ptr.is_null() {
        return None;
    }
    Some(ptr as *mut u8)
}

#[cfg(windows)]
fn reserve_writable_code_pages(len: usize) -> Option<*mut u8> {
    use windows_sys::Win32::System::Memory::{
        VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE,
    };
    let ptr = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            len,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if ptr.is_null() {
        return None;
    }
    Some(ptr as *mut u8)
}

#[cfg(unix)]
fn seal_code_pages(ptr: *mut u8, len: usize) -> bool {
    let rc = unsafe {
        libc::mprotect(
            ptr as *mut libc::c_void,
            len,
            libc::PROT_READ | libc::PROT_EXEC,
        )
    };
    rc == 0
}

#[cfg(windows)]
fn seal_code_pages(ptr: *mut u8, len: usize) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READ};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut previous = 0u32;
    let protected = unsafe {
        VirtualProtect(
            ptr as *const std::ffi::c_void,
            len,
            PAGE_EXECUTE_READ,
            &mut previous,
        )
    };
    if protected == 0 {
        return false;
    }
    unsafe { FlushInstructionCache(GetCurrentProcess(), ptr as *const std::ffi::c_void, len) != 0 }
}

#[cfg(unix)]
unsafe fn release_code_pages(ptr: *mut u8, len: usize) {
    libc::munmap(ptr as *mut libc::c_void, len);
}

#[cfg(windows)]
unsafe fn release_code_pages(ptr: *mut u8, _len: usize) {
    use windows_sys::Win32::System::Memory::{VirtualFree, MEM_RELEASE};
    VirtualFree(ptr as *mut std::ffi::c_void, 0, MEM_RELEASE);
}

// cite: art jit_code_cache.cc#AddMethod
#[derive(Default)]
struct CodeSlabAllocator {
    slabs: Vec<CodeSlab>,
    direct_invoke_entry: Option<*const u8>,
}

impl CodeSlabAllocator {
    fn page_size() -> usize {
        host_page_size()
    }

    fn ensure_direct_invoke_stub(&mut self, abi: ObjectMethodAbi) -> Option<*const u8> {
        if let Some(entry) = self.direct_invoke_entry {
            return Some(entry);
        }
        let mut compiler = BlobCompiler::new()?;
        let blob = compiler.compile_direct_invoke_stub()?;
        let entries = self.install_batch_with_syms(&[&blob], abi.symbol_table(std::ptr::null()))?;
        let entry = entries.first()?.entry;
        self.direct_invoke_entry = Some(entry);
        Some(entry)
    }

    fn install_batch(
        &mut self,
        blobs: &[&CompiledCodeBlob],
        abi: ObjectMethodAbi,
    ) -> Option<Vec<CompiledObjectFn>> {
        if blobs.is_empty() {
            return Some(Vec::new());
        }
        let direct_invoke = self.ensure_direct_invoke_stub(abi)?;
        self.install_batch_with_syms(blobs, abi.symbol_table(direct_invoke))
    }

    fn install_batch_with_syms(
        &mut self,
        blobs: &[&CompiledCodeBlob],
        syms: [*const u8; ABI_SYM_COUNT],
    ) -> Option<Vec<CompiledObjectFn>> {
        if blobs.is_empty() {
            return Some(Vec::new());
        }
        let mut offsets = Vec::with_capacity(blobs.len());
        let mut total: usize = 0;
        for blob in blobs {
            total = (total + 15) & !15;
            offsets.push(total);
            total = total.checked_add(blob.code.len())?;
        }
        if total == 0 {
            return None;
        }
        let page = Self::page_size();
        let alloc_len = total.checked_add(page - 1)? & !(page - 1);
        let base = reserve_writable_code_pages(alloc_len)?;
        let slab = CodeSlab {
            ptr: base,
            len: alloc_len,
        };
        let mut entries = Vec::with_capacity(blobs.len());
        for (blob, &off) in blobs.iter().zip(offsets.iter()) {
            let fn_ptr = unsafe { base.add(off) };
            unsafe {
                std::ptr::copy_nonoverlapping(blob.code.as_ptr(), fn_ptr, blob.code.len());
            }
            for reloc in &blob.relocs {
                let rel_off = reloc.offset as usize;
                if rel_off >= blob.code.len() {
                    return None;
                }
                let at = unsafe { fn_ptr.add(rel_off) };
                let sym_addr = match reloc.target {
                    RelocTargetKind::AbiSym(idx) => *syms.get(usize::from(idx))?,
                    RelocTargetKind::SelfOffset(code_off) => {
                        let co = code_off as usize;
                        if co > blob.code.len() {
                            return None;
                        }
                        unsafe { fn_ptr.add(co) as *const u8 }
                    }
                };
                let target = unsafe { sym_addr.offset(isize::try_from(reloc.addend).ok()?) };
                match reloc.kind {
                    CodeRelocKind::Abs8 => {
                        if rel_off + 8 > blob.code.len() {
                            return None;
                        }
                        unsafe {
                            std::ptr::write_unaligned(at as *mut u64, target as usize as u64);
                        }
                    }
                    CodeRelocKind::Abs4 => {
                        if rel_off + 4 > blob.code.len() {
                            return None;
                        }
                        let val = u32::try_from(target as usize).ok()?;
                        unsafe {
                            std::ptr::write_unaligned(at as *mut u32, val);
                        }
                    }
                    CodeRelocKind::X86PcRel4 => {
                        if rel_off + 4 > blob.code.len() {
                            return None;
                        }
                        let pcrel = i32::try_from((target as isize) - (at as isize)).ok()?;
                        unsafe {
                            std::ptr::write_unaligned(at as *mut i32, pcrel);
                        }
                    }
                    CodeRelocKind::Arm64Call => {
                        if rel_off + 4 > blob.code.len() {
                            return None;
                        }
                        let diff = ((target as isize) - (at as isize)) >> 2;
                        if diff >> 26 != -1 && diff >> 26 != 0 {
                            return None;
                        }
                        let imm26 = ((diff as u32) << 6) >> 6;
                        unsafe {
                            let iptr = at as *mut u32;
                            let inst = iptr.read_unaligned();
                            iptr.write_unaligned(inst | imm26);
                        }
                    }
                    CodeRelocKind::Aarch64AdrPrelPgHi21 => {
                        if rel_off + 4 > blob.code.len() {
                            return None;
                        }
                        let pcrel =
                            i32::try_from(((target as isize) & !0xfff) - ((at as isize) & !0xfff))
                                .ok()?;
                        let hi21 = (pcrel >> 12) as u32;
                        let lo = (hi21 & 0x3) << 29;
                        let hi = (hi21 & 0x1ffffc) << 3;
                        unsafe {
                            let iptr = at as *mut u32;
                            let inst = iptr.read_unaligned();
                            iptr.write_unaligned(inst | lo | hi);
                        }
                    }
                    CodeRelocKind::Aarch64AddAbsLo12Nc => {
                        if rel_off + 4 > blob.code.len() {
                            return None;
                        }
                        let imm12 = ((target as usize as u32) & 0xfff) << 10;
                        unsafe {
                            let iptr = at as *mut u32;
                            let inst = iptr.read_unaligned();
                            iptr.write_unaligned(inst | imm12);
                        }
                    }
                }
            }
            entries.push(CompiledObjectFn {
                entry: fn_ptr as *const u8,
            });
        }
        if !seal_code_pages(slab.ptr, slab.len) {
            return None;
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        unsafe {
            extern "C" {
                fn sys_icache_invalidate(start: *mut std::ffi::c_void, len: usize);
            }
            sys_icache_invalidate(slab.ptr as *mut std::ffi::c_void, slab.len);
        }
        self.slabs.push(slab);
        Some(entries)
    }

    fn install_one(
        &mut self,
        blob: &CompiledCodeBlob,
        abi: ObjectMethodAbi,
    ) -> Option<CompiledObjectFn> {
        let mut v = self.install_batch(&[blob], abi)?;
        v.pop()
    }
}

struct ObjectFuncRefs {
    get_ref: cranelift_codegen::ir::FuncRef,
    set_ref: cranelift_codegen::ir::FuncRef,
    get_long_ref: cranelift_codegen::ir::FuncRef,
    set_long_ref: cranelift_codegen::ir::FuncRef,
    get_float_bits_ref: cranelift_codegen::ir::FuncRef,
    set_float_bits_ref: cranelift_codegen::ir::FuncRef,
    iget_ref: cranelift_codegen::ir::FuncRef,
    aget_ref: cranelift_codegen::ir::FuncRef,
    aget_wide_ref: cranelift_codegen::ir::FuncRef,
    move_ref: cranelift_codegen::ir::FuncRef,
    iget_obj_ref: cranelift_codegen::ir::FuncRef,
    iget_long_ref: cranelift_codegen::ir::FuncRef,
    array_length_ref: cranelift_codegen::ir::FuncRef,
    aput_ref: cranelift_codegen::ir::FuncRef,
    check_cast_ref: cranelift_codegen::ir::FuncRef,
    iput_ref: cranelift_codegen::ir::FuncRef,
    sget_int_ref: cranelift_codegen::ir::FuncRef,
    sget_obj_ref: cranelift_codegen::ir::FuncRef,
    sget_long_ref: cranelift_codegen::ir::FuncRef,
    sput_field_ref: cranelift_codegen::ir::FuncRef,
    frem_ref: cranelift_codegen::ir::FuncRef,
    drem_ref: cranelift_codegen::ir::FuncRef,
    filled_new_array_ref: cranelift_codegen::ir::FuncRef,
    fill_array_data_ref: cranelift_codegen::ir::FuncRef,
    values_eq_ref: cranelift_codegen::ir::FuncRef,
    enum_ordinal_ref: cranelift_codegen::ir::FuncRef,
    enum_compare_to_ref: cranelift_codegen::ir::FuncRef,
    invoke_ref: cranelift_codegen::ir::FuncRef,
    move_result_ref: cranelift_codegen::ir::FuncRef,
    return_int_ref: cranelift_codegen::ir::FuncRef,
    return_void_ref: cranelift_codegen::ir::FuncRef,
    return_object_ref: cranelift_codegen::ir::FuncRef,
    new_instance_ref: cranelift_codegen::ir::FuncRef,
    new_array_ref: cranelift_codegen::ir::FuncRef,
    const_string_ref: cranelift_codegen::ir::FuncRef,
    const_class_ref: cranelift_codegen::ir::FuncRef,
    instance_of_ref: cranelift_codegen::ir::FuncRef,
    bail_ref: cranelift_codegen::ir::FuncRef,
    direct_finish_ref: Option<cranelift_codegen::ir::FuncRef>,
    direct_invoke_ref: Option<cranelift_codegen::ir::FuncRef>,
}

fn build_native_isa() -> Option<cranelift_codegen::isa::OwnedTargetIsa> {
    let mut flag_builder = settings::builder();
    let opt_level = std::env::var("WD_JIT_OPT_LEVEL").unwrap_or_else(|_| "none".to_owned());
    flag_builder.set("opt_level", &opt_level).ok()?;
    flag_builder.set("use_colocated_libcalls", "false").ok()?;
    flag_builder.set("is_pic", "false").ok()?;
    cranelift_native::builder()
        .ok()?
        .finish(settings::Flags::new(flag_builder))
        .ok()
}

fn declare_object_user_helpers(
    func: &mut cranelift_codegen::ir::Function,
    ptr: types::Type,
    call_conv: cranelift_codegen::isa::CallConv,
) -> ObjectFuncRefs {
    use cranelift_codegen::ir::{ExtFuncData, ExternalName, Signature, UserExternalName};

    let make_sig = |param_types: &[types::Type], ret: Option<types::Type>| {
        let mut sig = Signature::new(call_conv);
        for &ty in param_types {
            sig.params.push(AbiParam::new(ty));
        }
        if let Some(r) = ret {
            sig.returns.push(AbiParam::new(r));
        }
        sig
    };
    let sig_p2_rl = make_sig(&[ptr, types::I32, types::I32], Some(types::I64));
    let sig_p2 = make_sig(&[ptr, types::I32, types::I32], None);
    let sig_p1 = make_sig(&[ptr, types::I32], None);
    let sig_p0 = make_sig(&[ptr], None);
    let sig_p1_r = make_sig(&[ptr, types::I32], Some(types::I32));
    let sig_p2_r = make_sig(&[ptr, types::I32, types::I32], Some(types::I32));
    let sig_p3_r = make_sig(&[ptr, types::I32, types::I32, types::I32], Some(types::I32));
    let sig_p4_r = make_sig(
        &[ptr, types::I32, types::I32, types::I32, types::I32],
        Some(types::I32),
    );
    let sig_p5_r = make_sig(
        &[
            ptr,
            types::I32,
            types::I32,
            types::I32,
            types::I32,
            types::I32,
        ],
        Some(types::I32),
    );
    let sig_get_long = make_sig(&[ptr, types::I32, types::I32, ptr], Some(types::I64));
    let sig_set_long = make_sig(&[ptr, types::I32, types::I64], None);
    let sig_frem = make_sig(&[types::F32, types::F32], Some(types::F32));
    let sig_drem = make_sig(&[types::F64, types::F64], Some(types::F64));
    let sig_direct_invoke = make_sig(&[ptr, ptr, ptr, ptr, ptr, types::I64], Some(types::I32));

    let mut imp = |sym_id: u32, sig: &Signature| {
        let sig_ref = func.import_signature(sig.clone());
        let name_ref = func.declare_imported_user_function(UserExternalName::new(0, sym_id));
        func.import_function(ExtFuncData {
            name: ExternalName::user(name_ref),
            signature: sig_ref,
            colocated: false,
        })
    };

    ObjectFuncRefs {
        get_ref: imp(ABI_SYM_GET_INT, &sig_p2_rl),
        set_ref: imp(ABI_SYM_SET_INT, &sig_p2),
        get_long_ref: imp(ABI_SYM_GET_LONG, &sig_get_long),
        set_long_ref: imp(ABI_SYM_SET_LONG, &sig_set_long),
        get_float_bits_ref: imp(ABI_SYM_GET_FLOAT_BITS, &sig_p2_rl),
        set_float_bits_ref: imp(ABI_SYM_SET_FLOAT_BITS, &sig_p2),
        iget_ref: imp(ABI_SYM_IGET_INT, &sig_p5_r),
        aget_ref: imp(ABI_SYM_AGET, &sig_p4_r),
        aget_wide_ref: imp(ABI_SYM_AGET_WIDE, &sig_p4_r),
        move_ref: imp(ABI_SYM_MOVE, &sig_p2),
        iget_obj_ref: imp(ABI_SYM_IGET_OBJECT, &sig_p5_r),
        iget_long_ref: imp(ABI_SYM_IGET_LONG, &sig_p5_r),
        array_length_ref: imp(ABI_SYM_ARRAY_LENGTH, &sig_p3_r),
        aput_ref: imp(ABI_SYM_APUT, &sig_p4_r),
        check_cast_ref: imp(ABI_SYM_CHECK_CAST, &sig_p4_r),
        iput_ref: imp(ABI_SYM_IPUT_FIELD, &sig_p5_r),
        sget_int_ref: imp(ABI_SYM_SGET_INT, &sig_p4_r),
        sget_obj_ref: imp(ABI_SYM_SGET_OBJECT, &sig_p4_r),
        sget_long_ref: imp(ABI_SYM_SGET_LONG, &sig_p4_r),
        sput_field_ref: imp(ABI_SYM_SPUT_FIELD, &sig_p3_r),
        frem_ref: imp(ABI_SYM_FREM, &sig_frem),
        drem_ref: imp(ABI_SYM_DREM, &sig_drem),
        filled_new_array_ref: imp(ABI_SYM_FILLED_NEW_ARRAY, &sig_p2_r),
        fill_array_data_ref: imp(ABI_SYM_FILL_ARRAY_DATA, &sig_p2_r),
        values_eq_ref: imp(ABI_SYM_VALUES_EQ, &sig_p3_r),
        enum_ordinal_ref: imp(ABI_SYM_ENUM_ORDINAL, &sig_p2_rl),
        enum_compare_to_ref: imp(ABI_SYM_ENUM_COMPARE_TO, &sig_p4_r),
        invoke_ref: imp(ABI_SYM_INVOKE, &sig_p2_r),
        move_result_ref: imp(ABI_SYM_MOVE_RESULT, &sig_p3_r),
        return_int_ref: imp(ABI_SYM_RETURN_INT, &sig_p2_r),
        return_void_ref: imp(ABI_SYM_RETURN_VOID, &sig_p0),
        return_object_ref: imp(ABI_SYM_RETURN_OBJECT, &sig_p1),
        new_instance_ref: imp(ABI_SYM_NEW_INSTANCE, &sig_p3_r),
        new_array_ref: imp(ABI_SYM_NEW_ARRAY, &sig_p4_r),
        const_string_ref: imp(ABI_SYM_CONST_STRING, &sig_p3_r),
        const_class_ref: imp(ABI_SYM_CONST_CLASS, &sig_p3_r),
        instance_of_ref: imp(ABI_SYM_INSTANCE_OF, &sig_p5_r),
        bail_ref: imp(ABI_SYM_BAIL, &sig_p1_r),
        direct_finish_ref: Some(imp(ABI_SYM_DIRECT_FINISH, &sig_p1_r)),
        direct_invoke_ref: Some(imp(ABI_SYM_DIRECT_INVOKE, &sig_direct_invoke)),
    }
}

// cite: art jit_compiler.cc#CompileMethod
struct BlobCompiler {
    isa: cranelift_codegen::isa::OwnedTargetIsa,
    ctx: cranelift_codegen::Context,
    builder_ctx: FunctionBuilderContext,
}

impl BlobCompiler {
    fn new() -> Option<Self> {
        let isa = build_native_isa()?;
        Some(Self {
            isa,
            ctx: cranelift_codegen::Context::new(),
            builder_ctx: FunctionBuilderContext::new(),
        })
    }

    fn compile(
        &mut self,
        ops: &[ObjectOp],
        first_param_reg: u16,
        param_kinds: &[u8],
        invokes: &[SendInvoke],
    ) -> Option<CompiledCodeBlob> {
        use cranelift_codegen::ir::ExternalName;
        use cranelift_codegen::FinalizedRelocTarget;

        self.ctx.clear();
        let ptr = self.isa.frontend_config().pointer_type();
        let call_conv = self.isa.default_call_conv();
        self.ctx.func.signature = cranelift_codegen::ir::Signature::new(call_conv);
        for _ in 0..6 {
            self.ctx.func.signature.params.push(AbiParam::new(ptr));
        }
        self.ctx
            .func
            .signature
            .returns
            .push(AbiParam::new(types::I32));
        let helpers = declare_object_user_helpers(&mut self.ctx.func, ptr, call_conv);
        let (min_regs, field_sites, direct_safe) = build_object_function_ir(
            ptr,
            call_conv,
            &mut self.ctx.func,
            &mut self.builder_ctx,
            &helpers,
            ops,
            first_param_reg,
            param_kinds,
            invokes,
            true,
        )?;
        let mut ctrl = cranelift_codegen::control::ControlPlane::default();
        self.ctx.compile(&*self.isa, &mut ctrl).ok()?;
        let compiled = self.ctx.compiled_code()?;
        let code = compiled.code_buffer().to_vec();
        let user_funcs = self.ctx.func.params.user_named_funcs();
        let mut relocs = Vec::with_capacity(compiled.buffer.relocs().len());
        for reloc in compiled.buffer.relocs() {
            let kind = CodeRelocKind::from_cranelift(reloc.kind)?;
            let target = match &reloc.target {
                FinalizedRelocTarget::ExternalName(ExternalName::User(uref)) => {
                    let sym_id = user_funcs[*uref].index;
                    if (sym_id as usize) >= ABI_SYM_COUNT {
                        return None;
                    }
                    RelocTargetKind::AbiSym(sym_id as u16)
                }
                FinalizedRelocTarget::Func(code_offset) => {
                    RelocTargetKind::SelfOffset(*code_offset)
                }
                _ => return None,
            };
            relocs.push(CodeReloc {
                offset: reloc.offset,
                kind,
                target,
                addend: reloc.addend,
            });
        }
        Some(CompiledCodeBlob {
            code,
            relocs,
            min_regs,
            field_sites,
            direct_safe,
        })
    }

    // cite: art quick_trampoline_entrypoints.cc#artQuickToInterpreterBridge
    fn compile_direct_invoke_stub(&mut self) -> Option<CompiledCodeBlob> {
        use crate::vm_abi::{
            DIRECT_INVOKE_MAX_ARGS, INVOKE_CACHE_NOOP_VOID, INVOKE_CACHE_NULL_ASSERT,
        };
        use cranelift_codegen::ir::condcodes::IntCC;
        use cranelift_codegen::ir::{ExtFuncData, ExternalName, Signature, UserExternalName};
        use cranelift_codegen::FinalizedRelocTarget;

        self.ctx.clear();
        let ptr = self.isa.frontend_config().pointer_type();
        let call_conv = self.isa.default_call_conv();
        self.ctx.func.signature = Signature::new(call_conv);
        for _ in 0..5 {
            self.ctx.func.signature.params.push(AbiParam::new(ptr));
        }
        self.ctx
            .func
            .signature
            .params
            .push(AbiParam::new(types::I64));
        self.ctx
            .func
            .signature
            .returns
            .push(AbiParam::new(types::I32));

        let mut sig_invoke = Signature::new(call_conv);
        sig_invoke.params.push(AbiParam::new(ptr));
        sig_invoke.params.push(AbiParam::new(types::I32));
        sig_invoke.params.push(AbiParam::new(types::I32));
        sig_invoke.returns.push(AbiParam::new(types::I32));
        let invoke_sig_ref = self.ctx.func.import_signature(sig_invoke);
        let invoke_name = self
            .ctx
            .func
            .declare_imported_user_function(UserExternalName::new(0, ABI_SYM_INVOKE));
        let invoke_ref = self.ctx.func.import_function(ExtFuncData {
            name: ExternalName::user(invoke_name),
            signature: invoke_sig_ref,
            colocated: false,
        });

        let mut sig_take = Signature::new(call_conv);
        sig_take.params.push(AbiParam::new(ptr));
        sig_take.params.push(AbiParam::new(ptr));
        sig_take.params.push(AbiParam::new(types::I32));
        sig_take.params.push(AbiParam::new(types::I32));
        sig_take.params.push(AbiParam::new(types::I32));
        sig_take.returns.push(AbiParam::new(types::I32));
        let take_sig_ref = self.ctx.func.import_signature(sig_take);
        let take_name = self
            .ctx
            .func
            .declare_imported_user_function(UserExternalName::new(0, ABI_SYM_TAKE_DIRECT_RETURN));
        let take_ret_ref = self.ctx.func.import_function(ExtFuncData {
            name: ExternalName::user(take_name),
            signature: take_sig_ref,
            colocated: false,
        });

        let mut callee_sig = Signature::new(call_conv);
        for _ in 0..6 {
            callee_sig.params.push(AbiParam::new(ptr));
        }
        callee_sig.returns.push(AbiParam::new(types::I32));

        let mut fb = FunctionBuilder::new(&mut self.ctx.func, &mut self.builder_ctx);
        let callee_sig_ref = fb.import_signature(callee_sig);
        let c_env_slot =
            fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 48, 3));
        let c_tags_slot = fb.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            u32::from(DIRECT_CALL_MAX_REGS),
            3,
        ));
        let c_words_slot = fb.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            u32::from(DIRECT_CALL_MAX_REGS) * 8,
            3,
        ));

        let entry = fb.create_block();
        fb.append_block_params_for_function_params(entry);
        let env = fb.block_params(entry)[0];
        let tags_ptr = fb.block_params(entry)[1];
        let words_ptr = fb.block_params(entry)[2];
        let heap_ptr = fb.block_params(entry)[3];
        let slot_ptr = fb.block_params(entry)[4];
        let site_and_packed = fb.block_params(entry)[5];

        let b_ret_ok = fb.create_block();
        let b_check_null_assert = fb.create_block();
        let b_do_null_assert = fb.create_block();
        let b_check_direct = fb.create_block();
        let b_check_virt = fb.create_block();
        let b_virt = fb.create_block();
        let b_virt_layout = fb.create_block();
        let b_virt_try1 = fb.create_block();
        fb.set_cold_block(b_virt_try1);
        let b_check_target = fb.create_block();
        let chosen_target = fb.append_block_param(b_check_target, ptr);
        let b_setup = fb.create_block();
        let b_zero_tags = fb.create_block();
        let zero_off = fb.append_block_param(b_zero_tags, ptr);
        fb.set_cold_block(b_zero_tags);
        let b_setup_args = fb.create_block();
        let b_arg_loop = fb.create_block();
        let loop_idx = fb.append_block_param(b_arg_loop, ptr);
        let b_arg_body = fb.create_block();
        let b_arg_store = fb.create_block();
        let b_call = fb.create_block();
        let b_check_val = fb.create_block();
        let b_copy_ret = fb.create_block();
        let b_do_copy = fb.create_block();
        let b_copy_wide = fb.create_block();
        let b_direct_special = fb.create_block();
        fb.set_cold_block(b_direct_special);
        let slow_invoke = fb.create_block();
        fb.set_cold_block(slow_invoke);

        fb.switch_to_block(entry);
        fb.seal_block(entry);
        let t0_ptr = fb.ins().iadd_imm(
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, entries) as i64,
        );
        let exp_layout = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            t0_ptr,
            std::mem::offset_of!(JitInvokeCacheTarget, expected_layout) as i32,
        );
        let is_noop = fb.ins().icmp_imm(
            IntCC::Equal,
            exp_layout,
            i64::from(INVOKE_CACHE_NOOP_VOID as i32),
        );
        fb.ins()
            .brif(is_noop, b_ret_ok, &[], b_check_null_assert, &[]);

        fb.switch_to_block(b_check_null_assert);
        fb.seal_block(b_check_null_assert);
        let is_null_assert = fb.ins().icmp_imm(
            IntCC::Equal,
            exp_layout,
            i64::from(INVOKE_CACHE_NULL_ASSERT as i32),
        );
        fb.ins()
            .brif(is_null_assert, b_do_null_assert, &[], b_check_direct, &[]);

        fb.switch_to_block(b_do_null_assert);
        fb.seal_block(b_do_null_assert);
        let na_arg_idx_u16 = fb.ins().load(
            types::I16,
            MemFlags::trusted(),
            t0_ptr,
            std::mem::offset_of!(JitInvokeCacheTarget, first_param_reg) as i32,
        );
        let na_arg_idx = fb.ins().uextend(ptr, na_arg_idx_u16);
        let na_reg_off = fb.ins().ishl_imm(na_arg_idx, 1);
        let na_arg_regs_base = fb.ins().iadd_imm(
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, arg_regs) as i64,
        );
        let na_reg_ptr = fb.ins().iadd(na_arg_regs_base, na_reg_off);
        let na_reg_u16 = fb
            .ins()
            .load(types::I16, MemFlags::trusted(), na_reg_ptr, 0);
        let na_reg = fb.ins().uextend(ptr, na_reg_u16);
        let na_tag_addr = fb.ins().iadd(tags_ptr, na_reg);
        let na_tag = fb
            .ins()
            .load(types::I8, MemFlags::trusted(), na_tag_addr, 0);
        let na_non_null =
            fb.ins()
                .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, na_tag, REG_TAG_STRING);
        fb.ins().brif(na_non_null, b_ret_ok, &[], slow_invoke, &[]);

        fb.switch_to_block(b_check_direct);
        fb.seal_block(b_check_direct);
        let cur_depth = fb.ins().load(types::I8, MemFlags::trusted(), env, 2);
        let arg_count = fb.ins().load(
            types::I8,
            MemFlags::trusted(),
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, arg_count) as i32,
        );
        let depth_ok = fb
            .ins()
            .icmp_imm(IntCC::UnsignedLessThan, cur_depth, DIRECT_CALL_MAX_DEPTH);
        let argc_ok = fb.ins().icmp_imm(
            IntCC::UnsignedLessThanOrEqual,
            arg_count,
            DIRECT_INVOKE_MAX_ARGS as i64,
        );
        let can_direct = fb.ins().band(depth_ok, argc_ok);
        fb.ins()
            .brif(can_direct, b_check_virt, &[], slow_invoke, &[]);

        fb.switch_to_block(b_check_virt);
        fb.seal_block(b_check_virt);
        let is_virt = fb.ins().load(
            types::I8,
            MemFlags::trusted(),
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, is_virtual) as i32,
        );
        fb.ins()
            .brif(is_virt, b_virt, &[], b_check_target, &[t0_ptr.into()]);

        fb.switch_to_block(b_virt);
        fb.seal_block(b_virt);
        let arg0_u16 = fb.ins().load(
            types::I16,
            MemFlags::trusted(),
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, arg_regs) as i32,
        );
        let arg0 = fb.ins().uextend(ptr, arg0_u16);
        let rtag_addr = fb.ins().iadd(tags_ptr, arg0);
        let rtag = fb.ins().load(types::I8, MemFlags::trusted(), rtag_addr, 0);
        let arg0_off = fb.ins().ishl_imm(arg0, 3);
        let robj_addr = fb.ins().iadd(words_ptr, arg0_off);
        let obj_id = fb.ins().load(ptr, MemFlags::trusted(), robj_addr, 0);
        let obj_slot = fb.ins().band_imm(obj_id, OBJECT_SLOT_MASK as i64);
        let objects_len = fb.ins().load(
            ptr,
            MemFlags::trusted(),
            heap_ptr,
            std::mem::offset_of!(JitHeapView, objects_len) as i32,
        );
        let is_obj = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_OBJECT);
        let in_objs = fb
            .ins()
            .icmp(IntCC::UnsignedLessThan, obj_slot, objects_len);
        let pre_ok = fb.ins().band(is_obj, in_objs);
        fb.ins().brif(pre_ok, b_virt_layout, &[], slow_invoke, &[]);

        fb.switch_to_block(b_virt_layout);
        fb.seal_block(b_virt_layout);
        let objects_ptr = fb.ins().load(
            ptr,
            MemFlags::trusted(),
            heap_ptr,
            std::mem::offset_of!(JitHeapView, objects_ptr) as i32,
        );
        let hdr_off = fb
            .ins()
            .imul_imm(obj_slot, std::mem::size_of::<JitObjectHeader>() as i64);
        let hdr_ptr = fb.ins().iadd(objects_ptr, hdr_off);
        let hdr_layout = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            hdr_ptr,
            std::mem::offset_of!(JitObjectHeader, layout) as i32,
        );
        let layout_ok = fb.ins().icmp(IntCC::Equal, hdr_layout, exp_layout);
        fb.ins().brif(
            layout_ok,
            b_check_target,
            &[t0_ptr.into()],
            b_virt_try1,
            &[],
        );

        fb.switch_to_block(b_virt_try1);
        fb.seal_block(b_virt_try1);
        let t1_ptr = fb
            .ins()
            .iadd_imm(t0_ptr, std::mem::size_of::<JitInvokeCacheTarget>() as i64);
        let exp_layout1 = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            t1_ptr,
            std::mem::offset_of!(JitInvokeCacheTarget, expected_layout) as i32,
        );
        let layout1_ok = fb.ins().icmp(IntCC::Equal, hdr_layout, exp_layout1);
        fb.ins().brif(
            layout1_ok,
            b_check_target,
            &[t1_ptr.into()],
            slow_invoke,
            &[],
        );

        fb.switch_to_block(b_check_target);
        fb.seal_block(b_check_target);
        let ds = fb.ins().load(
            types::I8,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, direct_safe) as i32,
        );
        let ds_ok = fb.ins().icmp_imm(IntCC::NotEqual, ds, 0);
        fb.ins().brif(ds_ok, b_setup, &[], slow_invoke, &[]);

        fb.switch_to_block(b_setup);
        fb.seal_block(b_setup);
        let c_tags = fb.ins().stack_addr(ptr, c_tags_slot, 0);
        let c_words = fb.ins().stack_addr(ptr, c_words_slot, 0);
        let reg_count_u16 = fb.ins().load(
            types::I16,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, register_count) as i32,
        );
        let int_tags_8 = fb.ins().iconst(types::I64, 0x0202_0202_0202_0202u64 as i64);
        fb.ins().store(MemFlags::trusted(), int_tags_8, c_tags, 0);
        fb.ins().store(MemFlags::trusted(), int_tags_8, c_tags, 8);
        let reg_count_ptr = fb.ins().uextend(ptr, reg_count_u16);
        let need_more_tags = fb
            .ins()
            .icmp_imm(IntCC::UnsignedGreaterThan, reg_count_ptr, 16);
        let init_tag_off = fb.ins().iconst(ptr, 16);
        fb.ins().brif(
            need_more_tags,
            b_zero_tags,
            &[init_tag_off.into()],
            b_setup_args,
            &[],
        );

        fb.switch_to_block(b_zero_tags);
        let z_addr = fb.ins().iadd(c_tags, zero_off);
        fb.ins().store(MemFlags::trusted(), int_tags_8, z_addr, 0);
        let next_tag_off = fb.ins().iadd_imm(zero_off, 8);
        let more_tags = fb
            .ins()
            .icmp(IntCC::UnsignedLessThan, next_tag_off, reg_count_ptr);
        fb.ins().brif(
            more_tags,
            b_zero_tags,
            &[next_tag_off.into()],
            b_setup_args,
            &[],
        );
        fb.seal_block(b_zero_tags);

        fb.switch_to_block(b_setup_args);
        fb.seal_block(b_setup_args);
        let first_param_u16 = fb.ins().load(
            types::I16,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, first_param_reg) as i32,
        );
        let first_param = fb.ins().uextend(ptr, first_param_u16);
        let c_arg_tags = fb.ins().iadd(c_tags, first_param);
        let first_param_words = fb.ins().ishl_imm(first_param, 3);
        let c_arg_words = fb.ins().iadd(c_words, first_param_words);
        let arg_count_ptr = fb.ins().uextend(ptr, arg_count);
        let arg_regs_base = fb.ins().iadd_imm(
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, arg_regs) as i64,
        );
        let zero_ptr = fb.ins().iconst(ptr, 0);
        fb.ins().jump(b_arg_loop, &[zero_ptr.into()]);

        fb.switch_to_block(b_arg_loop);
        let more = fb
            .ins()
            .icmp(IntCC::UnsignedLessThan, loop_idx, arg_count_ptr);
        fb.ins().brif(more, b_arg_body, &[], b_call, &[]);

        fb.switch_to_block(b_arg_body);
        fb.seal_block(b_arg_body);
        let reg_off = fb.ins().ishl_imm(loop_idx, 1);
        let reg_ptr = fb.ins().iadd(arg_regs_base, reg_off);
        let arg_reg_u16 = fb.ins().load(types::I16, MemFlags::trusted(), reg_ptr, 0);
        let arg_reg = fb.ins().uextend(ptr, arg_reg_u16);
        let atag_addr = fb.ins().iadd(tags_ptr, arg_reg);
        let atag = fb.ins().load(types::I8, MemFlags::trusted(), atag_addr, 0);
        let shifted = fb.ins().iadd_imm(atag, -1);
        let arg_ok = fb
            .ins()
            .icmp_imm(IntCC::UnsignedLessThanOrEqual, shifted, 6);
        fb.ins().brif(arg_ok, b_arg_store, &[], slow_invoke, &[]);

        fb.switch_to_block(b_arg_store);
        fb.seal_block(b_arg_store);
        let aword_off = fb.ins().ishl_imm(arg_reg, 3);
        let aword_addr = fb.ins().iadd(words_ptr, aword_off);
        let aword = fb
            .ins()
            .load(types::I64, MemFlags::trusted(), aword_addr, 0);
        let dst_tag_addr = fb.ins().iadd(c_arg_tags, loop_idx);
        fb.ins().store(MemFlags::trusted(), atag, dst_tag_addr, 0);
        let dst_word_off = fb.ins().ishl_imm(loop_idx, 3);
        let dst_word_addr = fb.ins().iadd(c_arg_words, dst_word_off);
        fb.ins().store(MemFlags::trusted(), aword, dst_word_addr, 0);
        let next_idx = fb.ins().iadd_imm(loop_idx, 1);
        fb.ins().jump(b_arg_loop, &[next_idx.into()]);
        fb.seal_block(b_arg_loop);

        fb.switch_to_block(b_call);
        fb.seal_block(b_call);
        let c_env = fb.ins().stack_addr(ptr, c_env_slot, 0);
        let zero8 = fb.ins().iconst(types::I8, 0);
        let one8 = fb.ins().iconst(types::I8, 1);
        let zero32 = fb.ins().iconst(types::I32, 0);
        let next_depth = fb.ins().iadd_imm(cur_depth, 1);
        let callee_target = fb.ins().load(
            ptr,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, target) as i32,
        );
        fb.ins().store(MemFlags::trusted(), zero8, c_env, 0);
        fb.ins().store(MemFlags::trusted(), one8, c_env, 1);
        fb.ins().store(MemFlags::trusted(), next_depth, c_env, 2);
        fb.ins().store(MemFlags::trusted(), zero8, c_env, 3);
        fb.ins().store(MemFlags::trusted(), zero32, c_env, 4);
        fb.ins().store(MemFlags::trusted(), env, c_env, 8);
        fb.ins()
            .store(MemFlags::trusted(), callee_target, c_env, 16);
        fb.ins().store(MemFlags::trusted(), c_tags, c_env, 24);
        fb.ins().store(MemFlags::trusted(), c_words, c_env, 32);
        let null_boxed = fb.ins().iconst(ptr, 0);
        fb.ins().store(MemFlags::trusted(), null_boxed, c_env, 40);

        let callee_entry = fb.ins().load(
            ptr,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, entry) as i32,
        );
        let callee_fc = fb.ins().load(
            ptr,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, callee_field_caches) as i32,
        );
        let callee_ic = fb.ins().load(
            ptr,
            MemFlags::trusted(),
            chosen_target,
            std::mem::offset_of!(JitInvokeCacheTarget, callee_invoke_caches) as i32,
        );
        let call = fb.ins().call_indirect(
            callee_sig_ref,
            callee_entry,
            &[c_env, c_tags, c_words, heap_ptr, callee_fc, callee_ic],
        );
        let d_status = fb.inst_results(call)[0];
        let c_inv = fb.ins().load(types::I8, MemFlags::trusted(), c_env, 0);
        let old_inv = fb.ins().load(types::I8, MemFlags::trusted(), env, 0);
        let merged_inv = fb.ins().bor(old_inv, c_inv);
        fb.ins().store(MemFlags::trusted(), merged_inv, env, 0);
        let c_boxed = fb.ins().load(ptr, MemFlags::trusted(), c_env, 40);
        let has_boxed = fb.ins().icmp_imm(IntCC::NotEqual, c_boxed, 0);
        let b_no_boxed = fb.create_block();
        fb.ins()
            .brif(has_boxed, b_direct_special, &[], b_no_boxed, &[]);

        fb.switch_to_block(b_no_boxed);
        fb.seal_block(b_no_boxed);
        let is_void = fb
            .ins()
            .icmp_imm(IntCC::Equal, d_status, i64::from(JIT_STATUS_RETURN_VOID));
        fb.ins().brif(is_void, b_ret_ok, &[], b_check_val, &[]);

        fb.switch_to_block(b_check_val);
        fb.seal_block(b_check_val);
        let hi = fb.ins().ushr_imm(d_status, 16);
        let is_prim = fb
            .ins()
            .icmp_imm(IntCC::Equal, hi, i64::from(JIT_STATUS_RETURN_PRIM_TAG));
        let is_robj = fb
            .ins()
            .icmp_imm(IntCC::Equal, hi, i64::from(JIT_STATUS_RETURN_OBJ_TAG));
        let is_val = fb.ins().bor(is_prim, is_robj);
        fb.ins()
            .brif(is_val, b_copy_ret, &[], b_direct_special, &[]);

        fb.switch_to_block(b_copy_ret);
        fb.seal_block(b_copy_ret);
        let packed = fb.ins().ireduce(types::I32, site_and_packed);
        let has_res = fb.ins().icmp_imm(IntCC::NotEqual, packed, 0);
        fb.ins().brif(has_res, b_do_copy, &[], b_ret_ok, &[]);

        fb.switch_to_block(b_do_copy);
        fb.seal_block(b_do_copy);
        let src_u32 = fb.ins().band_imm(d_status, 0xffff);
        let src_ext = fb.ins().uextend(ptr, src_u32);
        let rtag_addr = fb.ins().iadd(c_tags, src_ext);
        let rtag = fb.ins().load(types::I8, MemFlags::trusted(), rtag_addr, 0);
        let rword_off = fb.ins().ishl_imm(src_ext, 3);
        let rword_addr = fb.ins().iadd(c_words, rword_off);
        let rword = fb
            .ins()
            .load(types::I64, MemFlags::trusted(), rword_addr, 0);
        let dst_u32 = fb.ins().band_imm(packed, 0xffff);
        let dst_u32 = fb.ins().ushr_imm(dst_u32, 1);
        let dst_ext = fb.ins().uextend(ptr, dst_u32);
        let dtag_addr = fb.ins().iadd(tags_ptr, dst_ext);
        fb.ins().store(MemFlags::trusted(), rtag, dtag_addr, 0);
        let dword_off = fb.ins().ishl_imm(dst_ext, 3);
        let dword_addr = fb.ins().iadd(words_ptr, dword_off);
        fb.ins().store(MemFlags::trusted(), rword, dword_addr, 0);
        let is_wide = fb.ins().band_imm(packed, 1);
        fb.ins().brif(is_wide, b_copy_wide, &[], b_ret_ok, &[]);

        fb.switch_to_block(b_copy_wide);
        fb.seal_block(b_copy_wide);
        fb.ins().store(MemFlags::trusted(), rtag, dtag_addr, 1);
        fb.ins().store(MemFlags::trusted(), rword, dword_addr, 8);
        fb.ins().jump(b_ret_ok, &[]);

        fb.switch_to_block(b_direct_special);
        fb.seal_block(b_direct_special);
        let sp_packed = fb.ins().ireduce(types::I32, site_and_packed);
        let sp_pc = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            slot_ptr,
            std::mem::offset_of!(JitInvokeCacheSlot, pc) as i32,
        );
        let sp_call = fb
            .ins()
            .call(take_ret_ref, &[env, c_env, sp_packed, sp_pc, d_status]);
        let sp_status = fb.inst_results(sp_call)[0];
        fb.ins().return_(&[sp_status]);

        fb.switch_to_block(slow_invoke);
        fb.seal_block(slow_invoke);
        let site_hi = fb.ins().ushr_imm(site_and_packed, 32);
        let site_i32 = fb.ins().ireduce(types::I32, site_hi);
        let packed_i32 = fb.ins().ireduce(types::I32, site_and_packed);
        let slow_call = fb.ins().call(invoke_ref, &[env, site_i32, packed_i32]);
        let slow_status = fb.inst_results(slow_call)[0];
        fb.ins().return_(&[slow_status]);

        fb.switch_to_block(b_ret_ok);
        fb.seal_block(b_ret_ok);
        let ok_zero = fb.ins().iconst(types::I32, 0);
        fb.ins().return_(&[ok_zero]);

        fb.finalize();

        let mut ctrl = cranelift_codegen::control::ControlPlane::default();
        self.ctx.compile(&*self.isa, &mut ctrl).ok()?;
        let compiled = self.ctx.compiled_code()?;
        let code = compiled.code_buffer().to_vec();
        let user_funcs = self.ctx.func.params.user_named_funcs();
        let mut relocs = Vec::with_capacity(compiled.buffer.relocs().len());
        for reloc in compiled.buffer.relocs() {
            let kind = CodeRelocKind::from_cranelift(reloc.kind)?;
            let target = match &reloc.target {
                FinalizedRelocTarget::ExternalName(ExternalName::User(uref)) => {
                    let sym_id = user_funcs[*uref].index;
                    if (sym_id as usize) >= ABI_SYM_COUNT {
                        return None;
                    }
                    RelocTargetKind::AbiSym(sym_id as u16)
                }
                FinalizedRelocTarget::Func(code_offset) => {
                    RelocTargetKind::SelfOffset(*code_offset)
                }
                _ => return None,
            };
            relocs.push(CodeReloc {
                offset: reloc.offset,
                kind,
                target,
                addend: reloc.addend,
            });
        }
        Some(CompiledCodeBlob {
            code,
            relocs,
            min_regs: 0,
            field_sites: 0,
            direct_safe: 0,
        })
    }
}

struct CompileJob {
    key: (usize, u32),
    ops: Vec<ObjectOp>,
    first_param_reg: u16,
    param_kinds: Vec<u8>,
    invokes: Vec<SendInvoke>,
}

struct CompileDone {
    key: (usize, u32),
    blob: Option<CompiledCodeBlob>,
}

// cite: art thread_pool.cc#ThreadPoolWorker::Run
struct BackgroundObjectCompiler {
    tx: Option<std::sync::mpsc::Sender<CompileJob>>,
    rx: std::sync::mpsc::Receiver<CompileDone>,
    ready_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl BackgroundObjectCompiler {
    fn new() -> Self {
        let (job_tx, job_rx) = std::sync::mpsc::channel::<CompileJob>();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<CompileDone>();
        let ready_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_ready = std::sync::Arc::clone(&ready_count);
        let worker_stop = std::sync::Arc::clone(&stop);
        let worker = std::thread::Builder::new()
            .name("aesopfenestra-jit".to_owned())
            .spawn(move || {
                let mut compiler = BlobCompiler::new();
                while let Ok(job) = job_rx.recv() {
                    if worker_stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let blob = compiler.as_mut().and_then(|c| {
                        c.compile(
                            &job.ops,
                            job.first_param_reg,
                            &job.param_kinds,
                            &job.invokes,
                        )
                    });
                    if done_tx.send(CompileDone { key: job.key, blob }).is_err() {
                        break;
                    }
                    worker_ready.fetch_add(1, std::sync::atomic::Ordering::Release);
                }
            })
            .ok();
        Self {
            tx: Some(job_tx),
            rx: done_rx,
            ready_count,
            stop,
            worker,
        }
    }

    fn submit(&self, job: CompileJob) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.send(job).is_ok())
    }

    #[inline]
    fn has_ready(&self) -> bool {
        self.ready_count.load(std::sync::atomic::Ordering::Acquire) > 0
    }

    fn drain_done(&self) -> Vec<CompileDone> {
        let mut out = Vec::new();
        while let Ok(done) = self.rx.try_recv() {
            self.ready_count
                .fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
            out.push(done);
        }
        out
    }
    fn stop_and_join(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        self.tx.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for BackgroundObjectCompiler {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

const AOT_CACHE_MAGIC: &[u8; 4] = b"WJTA";
const AOT_CACHE_VERSION: u32 = 11;

fn aot_arch_tag() -> u32 {
    if cfg!(target_arch = "x86_64") {
        1
    } else if cfg!(target_arch = "aarch64") {
        2
    } else {
        0
    }
}

fn aot_mode_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    let opt = std::env::var("WD_JIT_OPT_LEVEL").unwrap_or_else(|_| "none".to_owned());
    mix(opt.as_bytes());
    mix(&[u8::from(std::env::var_os("WD_NO_INLINE").is_some())]);
    let flat_jit = std::env::var_os("AESOP_FENESTRA_DEX3OAT_JIT").is_some()
        && std::env::var_os("AESOP_FENESTRA_DEX3OAT_GRAPH").is_none();
    let graph_jit = !flat_jit;
    mix(&[u8::from(graph_jit)]);
    mix(&[u8::from(flat_jit)]);
    hash
}

fn invoke_kind_to_u8(kind: crate::dex_interpreter::DexInvokeKind) -> u8 {
    use crate::dex_interpreter::DexInvokeKind;
    match kind {
        DexInvokeKind::Virtual => 0,
        DexInvokeKind::Super => 1,
        DexInvokeKind::Direct => 2,
        DexInvokeKind::Static => 3,
        DexInvokeKind::Interface => 4,
    }
}

fn invoke_kind_from_u8(v: u8) -> Option<crate::dex_interpreter::DexInvokeKind> {
    use crate::dex_interpreter::DexInvokeKind;
    match v {
        0 => Some(DexInvokeKind::Virtual),
        1 => Some(DexInvokeKind::Super),
        2 => Some(DexInvokeKind::Direct),
        3 => Some(DexInvokeKind::Static),
        4 => Some(DexInvokeKind::Interface),
        _ => None,
    }
}

// cite: art oat_writer.cc#OatWriter::WriteOatDexFiles
fn serialize_aot_cache(
    dex_checksum: u64,
    entries: &[((usize, u32), CompiledCodeBlob, std::rc::Rc<CompiledMeta>)],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len() * 512 + 32);
    out.extend_from_slice(AOT_CACHE_MAGIC);
    out.extend_from_slice(&AOT_CACHE_VERSION.to_le_bytes());
    out.extend_from_slice(&aot_arch_tag().to_le_bytes());
    out.extend_from_slice(&aot_mode_hash().to_le_bytes());
    out.extend_from_slice(&dex_checksum.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for ((dex_idx, code_off), blob, meta) in entries {
        out.extend_from_slice(&(*dex_idx as u32).to_le_bytes());
        out.extend_from_slice(&code_off.to_le_bytes());
        out.extend_from_slice(&blob.min_regs.to_le_bytes());
        out.extend_from_slice(&meta.register_count.to_le_bytes());
        out.extend_from_slice(&(blob.field_sites as u32).to_le_bytes());
        out.push(blob.direct_safe);
        out.extend_from_slice(&(blob.code.len() as u32).to_le_bytes());
        out.extend_from_slice(&blob.code);
        out.extend_from_slice(&(blob.relocs.len() as u32).to_le_bytes());
        for reloc in &blob.relocs {
            out.extend_from_slice(&reloc.offset.to_le_bytes());
            out.push(reloc.kind as u8);
            match reloc.target {
                RelocTargetKind::AbiSym(sym) => {
                    out.push(0);
                    out.extend_from_slice(&u32::from(sym).to_le_bytes());
                }
                RelocTargetKind::SelfOffset(off) => {
                    out.push(1);
                    out.extend_from_slice(&off.to_le_bytes());
                }
            }
            out.extend_from_slice(&reloc.addend.to_le_bytes());
        }
        out.extend_from_slice(&(meta.invokes.len() as u32).to_le_bytes());
        for invoke in &meta.invokes {
            out.extend_from_slice(&invoke.pc.to_le_bytes());
            out.push(invoke_kind_to_u8(invoke.kind));
            out.push(u8::from(invoke.range));
            out.extend_from_slice(&invoke.method_index.to_le_bytes());
            out.extend_from_slice(&(invoke.argument_registers.len() as u16).to_le_bytes());
            for &reg in &invoke.argument_registers {
                out.extend_from_slice(&reg.to_le_bytes());
            }
            match &invoke.declaring_class_descriptor {
                Some(desc) => {
                    out.push(1);
                    out.extend_from_slice(&(desc.len() as u32).to_le_bytes());
                    out.extend_from_slice(desc.as_bytes());
                }
                None => out.push(0),
            }
        }
        out.extend_from_slice(&(meta.deopt.len() as u32).to_le_bytes());
        for (&pc, frames) in &meta.deopt {
            out.extend_from_slice(&pc.to_le_bytes());
            out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
            for frame in frames {
                out.extend_from_slice(&frame.method_index.to_le_bytes());
                out.extend_from_slice(&(frame.dex_pc as u32).to_le_bytes());
                out.extend_from_slice(&frame.reg_base.to_le_bytes());
                out.extend_from_slice(&frame.reg_count.to_le_bytes());
                match &frame.declaring_class_descriptor {
                    Some(desc) => {
                        out.push(1);
                        out.extend_from_slice(&(desc.len() as u32).to_le_bytes());
                        out.extend_from_slice(desc.as_bytes());
                    }
                    None => out.push(0),
                }
            }
        }
    }
    out
}

// cite: art oat_file.cc#OatFileBase::Setup
fn deserialize_aot_cache(
    bytes: &[u8],
    expected_dex_checksum: u64,
) -> Option<Vec<((usize, u32), CompiledCodeBlob, CompiledMeta)>> {
    struct Cursor<'a> {
        data: &'a [u8],
        pos: usize,
    }
    impl<'a> Cursor<'a> {
        fn take(&mut self, n: usize) -> Option<&'a [u8]> {
            let end = self.pos.checked_add(n)?;
            let slice = self.data.get(self.pos..end)?;
            self.pos = end;
            Some(slice)
        }
        fn u8(&mut self) -> Option<u8> {
            Some(self.take(1)?[0])
        }
        fn u16(&mut self) -> Option<u16> {
            Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
        }
        fn u32(&mut self) -> Option<u32> {
            Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
        }
        fn u64(&mut self) -> Option<u64> {
            Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
        }
        fn i64(&mut self) -> Option<i64> {
            Some(i64::from_le_bytes(self.take(8)?.try_into().ok()?))
        }
        fn opt_rc_str(&mut self) -> Option<Option<std::rc::Rc<str>>> {
            match self.u8()? {
                0 => Some(None),
                1 => {
                    let len = self.u32()? as usize;
                    let s = std::str::from_utf8(self.take(len)?).ok()?;
                    Some(Some(std::rc::Rc::from(s)))
                }
                _ => None,
            }
        }
    }

    let mut cur = Cursor {
        data: bytes,
        pos: 0,
    };
    if cur.take(4)? != AOT_CACHE_MAGIC {
        return None;
    }
    if cur.u32()? != AOT_CACHE_VERSION {
        return None;
    }
    if cur.u32()? != aot_arch_tag() {
        return None;
    }
    if cur.u64()? != aot_mode_hash() {
        return None;
    }
    if cur.u64()? != expected_dex_checksum {
        return None;
    }
    let count = cur.u32()? as usize;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let dex_idx = cur.u32()? as usize;
        let code_off = cur.u32()?;
        let min_regs = cur.u16()?;
        let register_count = cur.u16()?;
        let field_sites = cur.u32()? as usize;
        let direct_safe = cur.u8()?;
        let code_len = cur.u32()? as usize;
        let code = cur.take(code_len)?.to_vec();
        let relocs_len = cur.u32()? as usize;
        let mut relocs = Vec::with_capacity(relocs_len);
        for _ in 0..relocs_len {
            let offset = cur.u32()?;
            let kind = CodeRelocKind::from_u8(cur.u8()?)?;
            let target = match cur.u8()? {
                0 => {
                    let sym = cur.u32()?;
                    if (sym as usize) >= ABI_SYM_COUNT {
                        return None;
                    }
                    RelocTargetKind::AbiSym(sym as u16)
                }
                1 => RelocTargetKind::SelfOffset(cur.u32()?),
                _ => return None,
            };
            let addend = cur.i64()?;
            relocs.push(CodeReloc {
                offset,
                kind,
                target,
                addend,
            });
        }
        let invokes_len = cur.u32()? as usize;
        let mut invokes = Vec::with_capacity(invokes_len);
        for _ in 0..invokes_len {
            let pc = cur.u32()?;
            let kind = invoke_kind_from_u8(cur.u8()?)?;
            let range = cur.u8()? != 0;
            let method_index = cur.u32()?;
            let arg_len = cur.u16()? as usize;
            let mut argument_registers =
                crate::dex_interpreter::DexInvocationRegisters::with_capacity(arg_len);
            for _ in 0..arg_len {
                argument_registers.push(cur.u16()?);
            }
            let declaring_class_descriptor = cur.opt_rc_str()?;
            invokes.push(CompiledInvoke {
                pc,
                kind,
                range,
                method_index,
                argument_registers,
                declaring_class_descriptor,
                can_direct_call: true,
            });
        }
        let deopt_len = cur.u32()? as usize;
        let mut deopt = HashMap::with_capacity(deopt_len);
        for _ in 0..deopt_len {
            let pc = cur.u32()?;
            let frames_len = cur.u16()? as usize;
            let mut frames = Vec::with_capacity(frames_len);
            for _ in 0..frames_len {
                let method_index = cur.u32()?;
                let dex_pc = cur.u32()? as usize;
                let reg_base = cur.u16()?;
                let reg_count = cur.u16()?;
                let declaring_class_descriptor = cur.opt_rc_str()?;
                frames.push(ResumePoint {
                    method_index,
                    declaring_class_descriptor,
                    dex_pc,
                    reg_base,
                    reg_count,
                });
            }
            deopt.insert(pc, frames);
        }
        let mut meta = CompiledMeta::new(deopt, invokes, register_count.max(min_regs));
        meta.set_field_cache_count(field_sites);
        meta.direct_safe = direct_safe;
        entries.push((
            (dex_idx, code_off),
            CompiledCodeBlob {
                code,
                relocs,
                min_regs,
                field_sites,
                direct_safe,
            },
            meta,
        ));
    }
    if cur.pos != bytes.len() {
        return None;
    }
    Some(entries)
}

#[cfg(test)]
// cite: art jit_code_cache.cc#AddMethod
struct ObjectHelperIds {
    get_id: cranelift_module::FuncId,
    set_id: cranelift_module::FuncId,
    get_long_id: cranelift_module::FuncId,
    set_long_id: cranelift_module::FuncId,
    get_float_bits_id: cranelift_module::FuncId,
    set_float_bits_id: cranelift_module::FuncId,
    iget_id: cranelift_module::FuncId,
    aget_id: cranelift_module::FuncId,
    aget_wide_id: cranelift_module::FuncId,
    move_id: cranelift_module::FuncId,
    iget_obj_id: cranelift_module::FuncId,
    iget_long_id: cranelift_module::FuncId,
    array_length_id: cranelift_module::FuncId,
    aput_id: cranelift_module::FuncId,
    check_cast_id: cranelift_module::FuncId,
    iput_id: cranelift_module::FuncId,
    sget_int_id: cranelift_module::FuncId,
    sget_obj_id: cranelift_module::FuncId,
    sget_long_id: cranelift_module::FuncId,
    sput_field_id: cranelift_module::FuncId,
    frem_id: cranelift_module::FuncId,
    drem_id: cranelift_module::FuncId,
    filled_new_array_id: cranelift_module::FuncId,
    fill_array_data_id: cranelift_module::FuncId,
    values_eq_id: cranelift_module::FuncId,
    enum_ordinal_id: cranelift_module::FuncId,
    enum_compare_to_id: cranelift_module::FuncId,
    invoke_id: cranelift_module::FuncId,
    move_result_id: cranelift_module::FuncId,
    return_int_id: cranelift_module::FuncId,
    return_void_id: cranelift_module::FuncId,
    return_object_id: cranelift_module::FuncId,
    new_instance_id: cranelift_module::FuncId,
    new_array_id: cranelift_module::FuncId,
    const_string_id: cranelift_module::FuncId,
    const_class_id: cranelift_module::FuncId,
    instance_of_id: cranelift_module::FuncId,
    bail_id: cranelift_module::FuncId,
}

#[cfg(test)]
fn init_object_module(abi: ObjectMethodAbi) -> Option<(JITModule, ObjectHelperIds)> {
    let mut flag_builder = settings::builder();
    let opt_level = std::env::var("WD_JIT_OPT_LEVEL").unwrap_or_else(|_| "none".to_owned());
    flag_builder.set("opt_level", &opt_level).ok()?;
    let isa = cranelift_native::builder()
        .ok()?
        .finish(settings::Flags::new(flag_builder))
        .ok()?;

    let mut builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
    builder.symbol("rt_get_int", abi.get_int as *const u8);
    builder.symbol("rt_set_int", abi.set_int as *const u8);
    builder.symbol("rt_get_long", abi.get_long as *const u8);
    builder.symbol("rt_set_long", abi.set_long as *const u8);
    builder.symbol("rt_get_float_bits", abi.get_float_bits as *const u8);
    builder.symbol("rt_set_float_bits", abi.set_float_bits as *const u8);
    builder.symbol("rt_iget_int", abi.iget_int as *const u8);
    builder.symbol("rt_aget", abi.aget as *const u8);
    builder.symbol("rt_aget_wide", abi.aget_wide as *const u8);
    builder.symbol("rt_move", abi.move_reg as *const u8);
    builder.symbol("rt_iget_object", abi.iget_object as *const u8);
    builder.symbol("rt_iget_long", abi.iget_long as *const u8);
    builder.symbol("rt_array_length", abi.array_length as *const u8);
    builder.symbol("rt_aput", abi.aput as *const u8);
    builder.symbol("rt_check_cast", abi.check_cast as *const u8);
    builder.symbol("rt_iput_field", abi.iput_field as *const u8);
    builder.symbol("rt_sget_int", abi.sget_int as *const u8);
    builder.symbol("rt_sget_object", abi.sget_object as *const u8);
    builder.symbol("rt_sget_long", abi.sget_long as *const u8);
    builder.symbol("rt_sput_field", abi.sput_field as *const u8);
    builder.symbol("rt_frem", abi.frem as *const u8);
    builder.symbol("rt_drem", abi.drem as *const u8);
    builder.symbol("rt_filled_new_array", abi.filled_new_array as *const u8);
    builder.symbol("rt_fill_array_data", abi.fill_array_data as *const u8);
    builder.symbol("rt_values_eq", abi.values_eq as *const u8);
    builder.symbol("rt_enum_ordinal", abi.enum_ordinal as *const u8);
    builder.symbol("rt_enum_compare_to", abi.enum_compare_to as *const u8);
    builder.symbol("rt_invoke", abi.invoke as *const u8);
    builder.symbol("rt_move_result", abi.move_result as *const u8);
    builder.symbol("rt_return_int", abi.return_int as *const u8);
    builder.symbol("rt_return_void", abi.return_void as *const u8);
    builder.symbol("rt_return_object", abi.return_object as *const u8);
    builder.symbol("rt_new_instance", abi.new_instance as *const u8);
    builder.symbol("rt_new_array", abi.new_array as *const u8);
    builder.symbol("rt_const_string", abi.const_string as *const u8);
    builder.symbol("rt_const_class", abi.const_class as *const u8);
    builder.symbol("rt_instance_of", abi.instance_of as *const u8);
    builder.symbol("rt_bail", abi.bail as *const u8);
    let mut module = JITModule::new(builder);
    let ptr = module.target_config().pointer_type();

    let mut sig_p2_rl = module.make_signature();
    sig_p2_rl.params.push(AbiParam::new(ptr));
    sig_p2_rl.params.push(AbiParam::new(types::I32));
    sig_p2_rl.params.push(AbiParam::new(types::I32));
    sig_p2_rl.returns.push(AbiParam::new(types::I64));
    let mut sig_p2 = module.make_signature();
    sig_p2.params.push(AbiParam::new(ptr));
    sig_p2.params.push(AbiParam::new(types::I32));
    sig_p2.params.push(AbiParam::new(types::I32));
    let mut sig_p1 = module.make_signature();
    sig_p1.params.push(AbiParam::new(ptr));
    sig_p1.params.push(AbiParam::new(types::I32));
    let mut sig_p0 = module.make_signature();
    sig_p0.params.push(AbiParam::new(ptr));
    let mut sig_p1_r = module.make_signature();
    sig_p1_r.params.push(AbiParam::new(ptr));
    sig_p1_r.params.push(AbiParam::new(types::I32));
    sig_p1_r.returns.push(AbiParam::new(types::I32));
    let mut sig_p2_r = module.make_signature();
    sig_p2_r.params.push(AbiParam::new(ptr));
    sig_p2_r.params.push(AbiParam::new(types::I32));
    sig_p2_r.params.push(AbiParam::new(types::I32));
    sig_p2_r.returns.push(AbiParam::new(types::I32));
    let mut sig_p3_r = module.make_signature();
    sig_p3_r.params.push(AbiParam::new(ptr));
    sig_p3_r.params.push(AbiParam::new(types::I32));
    sig_p3_r.params.push(AbiParam::new(types::I32));
    sig_p3_r.params.push(AbiParam::new(types::I32));
    sig_p3_r.returns.push(AbiParam::new(types::I32));
    let mut sig_p4_r = module.make_signature();
    sig_p4_r.params.push(AbiParam::new(ptr));
    sig_p4_r.params.push(AbiParam::new(types::I32));
    sig_p4_r.params.push(AbiParam::new(types::I32));
    sig_p4_r.params.push(AbiParam::new(types::I32));
    sig_p4_r.params.push(AbiParam::new(types::I32));
    sig_p4_r.returns.push(AbiParam::new(types::I32));
    let mut sig_p5_r = module.make_signature();
    sig_p5_r.params.push(AbiParam::new(ptr));
    sig_p5_r.params.push(AbiParam::new(types::I32));
    sig_p5_r.params.push(AbiParam::new(types::I32));
    sig_p5_r.params.push(AbiParam::new(types::I32));
    sig_p5_r.params.push(AbiParam::new(types::I32));
    sig_p5_r.params.push(AbiParam::new(types::I32));
    sig_p5_r.returns.push(AbiParam::new(types::I32));
    let mut sig_get_long = module.make_signature();
    sig_get_long.params.push(AbiParam::new(ptr));
    sig_get_long.params.push(AbiParam::new(types::I32));
    sig_get_long.params.push(AbiParam::new(types::I32));
    sig_get_long.params.push(AbiParam::new(ptr));
    sig_get_long.returns.push(AbiParam::new(types::I64));
    let mut sig_set_long = module.make_signature();
    sig_set_long.params.push(AbiParam::new(ptr));
    sig_set_long.params.push(AbiParam::new(types::I32));
    sig_set_long.params.push(AbiParam::new(types::I64));
    let mut sig_frem = module.make_signature();
    sig_frem.params.push(AbiParam::new(types::F32));
    sig_frem.params.push(AbiParam::new(types::F32));
    sig_frem.returns.push(AbiParam::new(types::F32));
    let mut sig_drem = module.make_signature();
    sig_drem.params.push(AbiParam::new(types::F64));
    sig_drem.params.push(AbiParam::new(types::F64));
    sig_drem.returns.push(AbiParam::new(types::F64));

    let helpers = ObjectHelperIds {
        get_id: module
            .declare_function("rt_get_int", Linkage::Import, &sig_p2_rl)
            .ok()?,
        set_id: module
            .declare_function("rt_set_int", Linkage::Import, &sig_p2)
            .ok()?,
        get_long_id: module
            .declare_function("rt_get_long", Linkage::Import, &sig_get_long)
            .ok()?,
        set_long_id: module
            .declare_function("rt_set_long", Linkage::Import, &sig_set_long)
            .ok()?,
        get_float_bits_id: module
            .declare_function("rt_get_float_bits", Linkage::Import, &sig_p2_rl)
            .ok()?,
        set_float_bits_id: module
            .declare_function("rt_set_float_bits", Linkage::Import, &sig_p2)
            .ok()?,
        iget_id: module
            .declare_function("rt_iget_int", Linkage::Import, &sig_p5_r)
            .ok()?,
        aget_id: module
            .declare_function("rt_aget", Linkage::Import, &sig_p4_r)
            .ok()?,
        aget_wide_id: module
            .declare_function("rt_aget_wide", Linkage::Import, &sig_p4_r)
            .ok()?,
        move_id: module
            .declare_function("rt_move", Linkage::Import, &sig_p2)
            .ok()?,
        iget_obj_id: module
            .declare_function("rt_iget_object", Linkage::Import, &sig_p5_r)
            .ok()?,
        iget_long_id: module
            .declare_function("rt_iget_long", Linkage::Import, &sig_p5_r)
            .ok()?,
        array_length_id: module
            .declare_function("rt_array_length", Linkage::Import, &sig_p3_r)
            .ok()?,
        aput_id: module
            .declare_function("rt_aput", Linkage::Import, &sig_p4_r)
            .ok()?,
        check_cast_id: module
            .declare_function("rt_check_cast", Linkage::Import, &sig_p4_r)
            .ok()?,
        iput_id: module
            .declare_function("rt_iput_field", Linkage::Import, &sig_p5_r)
            .ok()?,
        sget_int_id: module
            .declare_function("rt_sget_int", Linkage::Import, &sig_p4_r)
            .ok()?,
        sget_obj_id: module
            .declare_function("rt_sget_object", Linkage::Import, &sig_p4_r)
            .ok()?,
        sget_long_id: module
            .declare_function("rt_sget_long", Linkage::Import, &sig_p4_r)
            .ok()?,
        sput_field_id: module
            .declare_function("rt_sput_field", Linkage::Import, &sig_p3_r)
            .ok()?,
        frem_id: module
            .declare_function("rt_frem", Linkage::Import, &sig_frem)
            .ok()?,
        drem_id: module
            .declare_function("rt_drem", Linkage::Import, &sig_drem)
            .ok()?,
        filled_new_array_id: module
            .declare_function("rt_filled_new_array", Linkage::Import, &sig_p2_r)
            .ok()?,
        fill_array_data_id: module
            .declare_function("rt_fill_array_data", Linkage::Import, &sig_p2_r)
            .ok()?,
        values_eq_id: module
            .declare_function("rt_values_eq", Linkage::Import, &sig_p3_r)
            .ok()?,
        enum_ordinal_id: module
            .declare_function("rt_enum_ordinal", Linkage::Import, &sig_p2_rl)
            .ok()?,
        enum_compare_to_id: module
            .declare_function("rt_enum_compare_to", Linkage::Import, &sig_p4_r)
            .ok()?,
        invoke_id: module
            .declare_function("rt_invoke", Linkage::Import, &sig_p2_r)
            .ok()?,
        move_result_id: module
            .declare_function("rt_move_result", Linkage::Import, &sig_p3_r)
            .ok()?,
        return_int_id: module
            .declare_function("rt_return_int", Linkage::Import, &sig_p2_r)
            .ok()?,
        return_void_id: module
            .declare_function("rt_return_void", Linkage::Import, &sig_p0)
            .ok()?,
        return_object_id: module
            .declare_function("rt_return_object", Linkage::Import, &sig_p1)
            .ok()?,
        new_instance_id: module
            .declare_function("rt_new_instance", Linkage::Import, &sig_p3_r)
            .ok()?,
        new_array_id: module
            .declare_function("rt_new_array", Linkage::Import, &sig_p4_r)
            .ok()?,
        const_string_id: module
            .declare_function("rt_const_string", Linkage::Import, &sig_p3_r)
            .ok()?,
        const_class_id: module
            .declare_function("rt_const_class", Linkage::Import, &sig_p3_r)
            .ok()?,
        instance_of_id: module
            .declare_function("rt_instance_of", Linkage::Import, &sig_p5_r)
            .ok()?,
        bail_id: module
            .declare_function("rt_bail", Linkage::Import, &sig_p1_r)
            .ok()?,
    };
    Some((module, helpers))
}

#[cfg(test)]
// cite: art jit_code_cache.cc#AddMethod
struct SharedObjectCompiler {
    compiler: BlobCompiler,
    slabs: CodeSlabAllocator,
    abi: ObjectMethodAbi,
}

#[cfg(test)]
impl SharedObjectCompiler {
    fn new(abi: ObjectMethodAbi) -> Option<Self> {
        Some(Self {
            compiler: BlobCompiler::new()?,
            slabs: CodeSlabAllocator::default(),
            abi,
        })
    }

    fn compile(
        &mut self,
        ops: &[ObjectOp],
        first_param_reg: u16,
        invokes: &[CompiledInvoke],
    ) -> Option<(CompiledObjectFn, u16, usize, u8)> {
        let send_invokes: Vec<SendInvoke> = invokes.iter().map(SendInvoke::from).collect();
        let blob = self
            .compiler
            .compile(ops, first_param_reg, &[], &send_invokes)?;
        let entry = self.slabs.install_one(&blob, self.abi)?;
        Some((entry, blob.min_regs, blob.field_sites, blob.direct_safe))
    }
}

#[cfg(test)]
pub fn compile_object_method(
    ops: &[ObjectOp],
    first_param_reg: u16,
    abi: ObjectMethodAbi,
) -> Option<CompiledObjectMethod> {
    let (mut module, helper_ids) = init_object_module(abi)?;
    let mut ctx = module.make_context();
    let mut builder_ctx = FunctionBuilderContext::new();
    module.clear_context(&mut ctx);
    let ptr = module.target_config().pointer_type();
    let call_conv = module.isa().default_call_conv();
    ctx.func.signature.params.push(AbiParam::new(ptr));
    ctx.func.signature.returns.push(AbiParam::new(types::I32));
    let helpers = ObjectFuncRefs {
        get_ref: module.declare_func_in_func(helper_ids.get_id, &mut ctx.func),
        set_ref: module.declare_func_in_func(helper_ids.set_id, &mut ctx.func),
        get_long_ref: module.declare_func_in_func(helper_ids.get_long_id, &mut ctx.func),
        set_long_ref: module.declare_func_in_func(helper_ids.set_long_id, &mut ctx.func),
        get_float_bits_ref: module
            .declare_func_in_func(helper_ids.get_float_bits_id, &mut ctx.func),
        set_float_bits_ref: module
            .declare_func_in_func(helper_ids.set_float_bits_id, &mut ctx.func),
        iget_ref: module.declare_func_in_func(helper_ids.iget_id, &mut ctx.func),
        aget_ref: module.declare_func_in_func(helper_ids.aget_id, &mut ctx.func),
        aget_wide_ref: module.declare_func_in_func(helper_ids.aget_wide_id, &mut ctx.func),
        move_ref: module.declare_func_in_func(helper_ids.move_id, &mut ctx.func),
        iget_obj_ref: module.declare_func_in_func(helper_ids.iget_obj_id, &mut ctx.func),
        iget_long_ref: module.declare_func_in_func(helper_ids.iget_long_id, &mut ctx.func),
        array_length_ref: module.declare_func_in_func(helper_ids.array_length_id, &mut ctx.func),
        aput_ref: module.declare_func_in_func(helper_ids.aput_id, &mut ctx.func),
        check_cast_ref: module.declare_func_in_func(helper_ids.check_cast_id, &mut ctx.func),
        iput_ref: module.declare_func_in_func(helper_ids.iput_id, &mut ctx.func),
        sget_int_ref: module.declare_func_in_func(helper_ids.sget_int_id, &mut ctx.func),
        sget_obj_ref: module.declare_func_in_func(helper_ids.sget_obj_id, &mut ctx.func),
        sget_long_ref: module.declare_func_in_func(helper_ids.sget_long_id, &mut ctx.func),
        sput_field_ref: module.declare_func_in_func(helper_ids.sput_field_id, &mut ctx.func),
        frem_ref: module.declare_func_in_func(helper_ids.frem_id, &mut ctx.func),
        drem_ref: module.declare_func_in_func(helper_ids.drem_id, &mut ctx.func),
        filled_new_array_ref: module
            .declare_func_in_func(helper_ids.filled_new_array_id, &mut ctx.func),
        fill_array_data_ref: module
            .declare_func_in_func(helper_ids.fill_array_data_id, &mut ctx.func),
        values_eq_ref: module.declare_func_in_func(helper_ids.values_eq_id, &mut ctx.func),
        enum_ordinal_ref: module.declare_func_in_func(helper_ids.enum_ordinal_id, &mut ctx.func),
        enum_compare_to_ref: module
            .declare_func_in_func(helper_ids.enum_compare_to_id, &mut ctx.func),
        invoke_ref: module.declare_func_in_func(helper_ids.invoke_id, &mut ctx.func),
        move_result_ref: module.declare_func_in_func(helper_ids.move_result_id, &mut ctx.func),
        return_int_ref: module.declare_func_in_func(helper_ids.return_int_id, &mut ctx.func),
        return_void_ref: module.declare_func_in_func(helper_ids.return_void_id, &mut ctx.func),
        return_object_ref: module.declare_func_in_func(helper_ids.return_object_id, &mut ctx.func),
        new_instance_ref: module.declare_func_in_func(helper_ids.new_instance_id, &mut ctx.func),
        new_array_ref: module.declare_func_in_func(helper_ids.new_array_id, &mut ctx.func),
        const_string_ref: module.declare_func_in_func(helper_ids.const_string_id, &mut ctx.func),
        const_class_ref: module.declare_func_in_func(helper_ids.const_class_id, &mut ctx.func),
        instance_of_ref: module.declare_func_in_func(helper_ids.instance_of_id, &mut ctx.func),
        bail_ref: module.declare_func_in_func(helper_ids.bail_id, &mut ctx.func),
        direct_finish_ref: None,
        direct_invoke_ref: None,
    };
    build_object_function_ir(
        ptr,
        call_conv,
        &mut ctx.func,
        &mut builder_ctx,
        &helpers,
        ops,
        first_param_reg,
        &[],
        &[],
        false,
    )?;
    let func_id = module
        .declare_function("object_method", Linkage::Export, &ctx.func.signature)
        .ok()?;
    module.define_function(func_id, &mut ctx).ok()?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().ok()?;
    let entry = module.get_finalized_function(func_id);
    Some(CompiledObjectMethod {
        _module: module,
        entry,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_object_function_ir(
    ptr: types::Type,
    call_conv: cranelift_codegen::isa::CallConv,
    func: &mut cranelift_codegen::ir::Function,
    builder_ctx: &mut FunctionBuilderContext,
    helpers: &ObjectFuncRefs,
    ops: &[ObjectOp],
    first_param_reg: u16,
    param_kinds: &[u8],
    invokes: &[SendInvoke],
    direct_frame: bool,
) -> Option<(u16, usize, u8)> {
    use cranelift_codegen::ir::condcodes::IntCC;

    if ops.is_empty() {
        return None;
    }
    for op in ops {
        match op {
            ObjectOp::Goto { target }
            | ObjectOp::IfCmp { target, .. }
            | ObjectOp::IfCmpInt { target, .. }
            | ObjectOp::IfZero { target, .. }
            | ObjectOp::IfZeroInt { target, .. }
            | ObjectOp::IfZeroRef { target, .. } => {
                if *target >= ops.len() {
                    return None;
                }
            }
            ObjectOp::Switch {
                cases,
                default_target,
                ..
            } => {
                if *default_target >= ops.len() || cases.iter().any(|(_, t)| *t >= ops.len()) {
                    return None;
                }
            }
            _ => {}
        }
    }

    let mut is_leader = vec![false; ops.len()];
    is_leader[0] = true;
    for (index, op) in ops.iter().enumerate() {
        let (branch_target, terminates) = match op {
            ObjectOp::Goto { target } => (Some(*target), true),
            ObjectOp::IfCmp { target, .. }
            | ObjectOp::IfCmpInt { target, .. }
            | ObjectOp::IfZero { target, .. }
            | ObjectOp::IfZeroInt { target, .. }
            | ObjectOp::IfZeroRef { target, .. } => (Some(*target), true),
            ObjectOp::Switch {
                cases,
                default_target,
                ..
            } => {
                is_leader[*default_target] = true;
                for (_, target) in cases {
                    is_leader[*target] = true;
                }
                (None, true)
            }
            ObjectOp::Return { .. } | ObjectOp::ReturnVoid | ObjectOp::ReturnObject { .. } => {
                (None, true)
            }
            ObjectOp::Bail { .. } | ObjectOp::IntDivRemLit { literal: 0, .. } => (None, true),
            _ => (None, false),
        };
        if let Some(target) = branch_target {
            is_leader[target] = true;
        }
        if terminates && index + 1 < ops.len() {
            is_leader[index + 1] = true;
        }
    }

    let direct_safe = if direct_frame {
        compute_direct_safe(ops)
    } else {
        0
    };

    let mut fb = FunctionBuilder::new(func, builder_ctx);
    let _ = call_conv;
    let get_ref = helpers.get_ref;
    let set_ref = helpers.set_ref;
    let get_long_ref = helpers.get_long_ref;
    let set_long_ref = helpers.set_long_ref;
    let get_float_bits_ref = helpers.get_float_bits_ref;
    let set_float_bits_ref = helpers.set_float_bits_ref;
    let iget_ref = helpers.iget_ref;
    let aget_ref = helpers.aget_ref;
    let aget_wide_ref = helpers.aget_wide_ref;
    let move_ref = helpers.move_ref;
    let iget_obj_ref = helpers.iget_obj_ref;
    let iget_long_ref = helpers.iget_long_ref;
    let array_length_ref = helpers.array_length_ref;
    let aput_ref = helpers.aput_ref;
    let check_cast_ref = helpers.check_cast_ref;
    let iput_ref = helpers.iput_ref;
    let sget_int_ref = helpers.sget_int_ref;
    let sget_obj_ref = helpers.sget_obj_ref;
    let sget_long_ref = helpers.sget_long_ref;
    let sput_field_ref = helpers.sput_field_ref;
    let frem_ref = helpers.frem_ref;
    let drem_ref = helpers.drem_ref;
    let filled_new_array_ref = helpers.filled_new_array_ref;
    let fill_array_data_ref = helpers.fill_array_data_ref;
    let values_eq_ref = helpers.values_eq_ref;
    let enum_ordinal_ref = helpers.enum_ordinal_ref;
    let enum_compare_to_ref = helpers.enum_compare_to_ref;
    let invoke_ref = helpers.invoke_ref;
    let move_result_ref = helpers.move_result_ref;
    let return_int_ref = helpers.return_int_ref;
    let return_void_ref = helpers.return_void_ref;
    let return_object_ref = helpers.return_object_ref;
    let new_instance_ref = helpers.new_instance_ref;
    let new_array_ref = helpers.new_array_ref;
    let const_string_ref = helpers.const_string_ref;
    let const_class_ref = helpers.const_class_ref;
    let bail_ref = helpers.bail_ref;

    let entry = fb.create_block();
    fb.append_block_params_for_function_params(entry);
    let env = fb.block_params(entry)[0];
    let frame_ptrs = if direct_frame {
        Some((fb.block_params(entry)[1], fb.block_params(entry)[2]))
    } else {
        None
    };
    let heap_ptrs = if direct_frame {
        Some((fb.block_params(entry)[3], fb.block_params(entry)[4]))
    } else {
        None
    };
    let invoke_caches_ptr = direct_frame.then(|| fb.block_params(entry)[5]);
    let mut field_site_idx: u32 = 0;

    let exit_block = fb.create_block();
    fb.set_cold_block(exit_block);
    let exit_status = fb.append_block_param(exit_block, types::I32);
    let shared_bail_block = fb.create_block();
    fb.set_cold_block(shared_bail_block);
    let shared_bail_pc = fb.append_block_param(shared_bail_block, types::I32);

    let mut op_block: HashMap<usize, Block> = HashMap::new();
    for (index, leader) in is_leader.iter().enumerate() {
        if *leader {
            op_block.insert(index, fb.create_block());
        }
    }

    fb.switch_to_block(entry);
    fb.seal_block(entry);

    let stable = object_int_stable_registers(ops, first_param_reg, param_kinds);
    let min_register_count = u16::try_from(stable.len()).ok()?;
    let mut shadow: Vec<Option<Variable>> = vec![None; stable.len()];
    for (register, is_stable) in stable.iter().enumerate() {
        if *is_stable {
            let var = fb.declare_var(types::I32);
            let zero = fb.ins().iconst(types::I32, 0);
            fb.def_var(var, zero);
            shadow[register] = Some(var);
        }
    }
    let long_stable = object_long_stable_registers(ops, &stable, first_param_reg, param_kinds);
    let mut long_shadow: Vec<Option<Variable>> = vec![None; long_stable.len()];
    for (register, is_stable) in long_stable.iter().enumerate() {
        if *is_stable {
            let var = fb.declare_var(types::I64);
            let zero = fb.ins().iconst(types::I64, 0);
            fb.def_var(var, zero);
            long_shadow[register] = Some(var);
        }
    }
    let shadow_int_params: Vec<(u16, Variable)> = shadow
        .iter()
        .enumerate()
        .filter_map(|(r, v)| {
            let reg = r as u16;
            (reg >= first_param_reg).then_some(v.map(|var| (reg, var)))?
        })
        .collect();
    let shadow_long_params: Vec<(u16, Variable)> = long_shadow
        .iter()
        .enumerate()
        .filter_map(|(r, v)| {
            let reg = r as u16;
            (reg >= first_param_reg).then_some(v.map(|var| (reg, var)))?
        })
        .collect();
    let prologue_bail_block = if let (Some((tags_ptr, words_ptr)), true) = (
        frame_ptrs,
        !shadow_int_params.is_empty() || !shadow_long_params.is_empty(),
    ) {
        let mut all_ok: Option<cranelift_codegen::ir::Value> = None;
        for &(r, _) in &shadow_int_params {
            let tag = fb
                .ins()
                .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(r));
            let ok = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_INT);
            all_ok = Some(match all_ok {
                Some(prev) => fb.ins().band(prev, ok),
                None => ok,
            });
        }
        for &(r, _) in &shadow_long_params {
            let tag = fb
                .ins()
                .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(r));
            let ok = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_LONG);
            all_ok = Some(match all_ok {
                Some(prev) => fb.ins().band(prev, ok),
                None => ok,
            });
        }
        let pbail = fb.create_block();
        fb.set_cold_block(pbail);
        let pload = fb.create_block();
        fb.ins().brif(all_ok.unwrap(), pload, &[], pbail, &[]);
        fb.switch_to_block(pload);
        fb.seal_block(pload);
        for &(r, var) in &shadow_int_params {
            let val = fb
                .ins()
                .load(types::I32, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
            fb.def_var(var, val);
        }
        for &(r, var) in &shadow_long_params {
            let val = fb
                .ins()
                .load(types::I64, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
            fb.def_var(var, val);
        }
        Some(pbail)
    } else {
        None
    };
    fb.ins().jump(op_block[&0], &[]);

    let reg = |fb: &mut FunctionBuilder, r: u16| fb.ins().iconst(types::I32, i64::from(r));
    let guard_direct_slow = |_fb: &mut FunctionBuilder| {};
    let emit_bail_jump = |fb: &mut FunctionBuilder, pc: u32| {
        let pcv = fb.ins().iconst(types::I32, i64::from(pc));
        fb.ins().jump(shared_bail_block, &[pcv.into()]);
    };
    let check_status =
        |fb: &mut FunctionBuilder, status: cranelift_codegen::ir::Value, exit: Block| {
            let cont = fb.create_block();
            fb.ins().brif(status, exit, &[status.into()], cont, &[]);
            fb.switch_to_block(cont);
            fb.seal_block(cont);
        };
    let read_reg = |fb: &mut FunctionBuilder, r: u16, pc: u32| -> cranelift_codegen::ir::Value {
        if let Some(var) = shadow[r as usize] {
            return fb.use_var(var);
        }
        if let Some((tags_ptr, words_ptr)) = frame_ptrs {
            let tag = fb
                .ins()
                .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(r));
            let is_int = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_INT);
            let ok_block = fb.create_block();
            let bail_block = fb.create_block();
            fb.set_cold_block(bail_block);
            fb.ins().brif(is_int, ok_block, &[], bail_block, &[]);
            fb.switch_to_block(bail_block);
            fb.seal_block(bail_block);
            emit_bail_jump(fb, pc);
            fb.switch_to_block(ok_block);
            fb.seal_block(ok_block);
            return fb
                .ins()
                .load(types::I32, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
        }
        let rr = fb.ins().iconst(types::I32, i64::from(r));
        let pcv = fb.ins().iconst(types::I32, i64::from(pc));
        let call = fb.ins().call(get_ref, &[env, rr, pcv]);
        let packed = fb.inst_results(call)[0];
        let status_wide = fb.ins().ushr_imm(packed, 32);
        let status = fb.ins().ireduce(types::I32, status_wide);
        let cont = fb.create_block();
        fb.ins()
            .brif(status, exit_block, &[status.into()], cont, &[]);
        fb.switch_to_block(cont);
        fb.seal_block(cont);
        fb.ins().ireduce(types::I32, packed)
    };
    let write_reg = |fb: &mut FunctionBuilder, r: u16, value: cranelift_codegen::ir::Value| {
        if let Some(var) = shadow[r as usize] {
            fb.def_var(var, value);
        } else if let Some((tags_ptr, words_ptr)) = frame_ptrs {
            let tag = fb.ins().iconst(types::I8, REG_TAG_INT);
            fb.ins()
                .store(MemFlags::trusted(), tag, tags_ptr, i32::from(r));
            let wide = fb.ins().uextend(types::I64, value);
            fb.ins()
                .store(MemFlags::trusted(), wide, words_ptr, i32::from(r) * 8);
        } else {
            let rr = fb.ins().iconst(types::I32, i64::from(r));
            fb.ins().call(set_ref, &[env, rr, value]);
        }
    };
    let status_slot =
        fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 4, 2));
    let read_wide = |fb: &mut FunctionBuilder, r: u16, pc: u32| -> cranelift_codegen::ir::Value {
        if let Some(var) = long_shadow[r as usize] {
            return fb.use_var(var);
        }
        if let Some((tags_ptr, words_ptr)) = frame_ptrs {
            let tag = fb
                .ins()
                .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(r));
            let is_long = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_LONG);
            let ok_block = fb.create_block();
            let bail_block = fb.create_block();
            fb.set_cold_block(bail_block);
            fb.ins().brif(is_long, ok_block, &[], bail_block, &[]);
            fb.switch_to_block(bail_block);
            fb.seal_block(bail_block);
            emit_bail_jump(fb, pc);
            fb.switch_to_block(ok_block);
            fb.seal_block(ok_block);
            return fb
                .ins()
                .load(types::I64, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
        }
        let rr = fb.ins().iconst(types::I32, i64::from(r));
        let pcv = fb.ins().iconst(types::I32, i64::from(pc));
        let addr = fb.ins().stack_addr(ptr, status_slot, 0);
        let call = fb.ins().call(get_long_ref, &[env, rr, pcv, addr]);
        let value = fb.inst_results(call)[0];
        let status = fb.ins().stack_load(types::I32, status_slot, 0);
        let cont = fb.create_block();
        fb.ins()
            .brif(status, exit_block, &[status.into()], cont, &[]);
        fb.switch_to_block(cont);
        fb.seal_block(cont);
        value
    };
    let write_wide = |fb: &mut FunctionBuilder, r: u16, value: cranelift_codegen::ir::Value| {
        if let Some(var) = long_shadow[r as usize] {
            fb.def_var(var, value);
        } else if let Some((tags_ptr, words_ptr)) = frame_ptrs {
            let tag = fb.ins().iconst(types::I8, REG_TAG_LONG);
            let ri = i32::from(r);
            fb.ins().store(MemFlags::trusted(), tag, tags_ptr, ri);
            fb.ins().store(MemFlags::trusted(), tag, tags_ptr, ri + 1);
            fb.ins()
                .store(MemFlags::trusted(), value, words_ptr, ri * 8);
            fb.ins()
                .store(MemFlags::trusted(), value, words_ptr, (ri + 1) * 8);
        } else {
            let rr = fb.ins().iconst(types::I32, i64::from(r));
            fb.ins().call(set_long_ref, &[env, rr, value]);
        }
    };
    let read_float_bits =
        |fb: &mut FunctionBuilder, r: u16, pc: u32| -> cranelift_codegen::ir::Value {
            if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                let tag = fb
                    .ins()
                    .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(r));
                let is_float = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_FLOAT);
                let is_int = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_INT);
                let ok = fb.ins().bor(is_float, is_int);
                let ok_block = fb.create_block();
                let bail_block = fb.create_block();
                fb.set_cold_block(bail_block);
                fb.ins().brif(ok, ok_block, &[], bail_block, &[]);
                fb.switch_to_block(bail_block);
                fb.seal_block(bail_block);
                emit_bail_jump(fb, pc);
                fb.switch_to_block(ok_block);
                fb.seal_block(ok_block);
                return fb
                    .ins()
                    .load(types::I32, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
            }
            let rr = fb.ins().iconst(types::I32, i64::from(r));
            let pcv = fb.ins().iconst(types::I32, i64::from(pc));
            let call = fb.ins().call(get_float_bits_ref, &[env, rr, pcv]);
            let packed = fb.inst_results(call)[0];
            let status_wide = fb.ins().ushr_imm(packed, 32);
            let status = fb.ins().ireduce(types::I32, status_wide);
            let cont = fb.create_block();
            fb.ins()
                .brif(status, exit_block, &[status.into()], cont, &[]);
            fb.switch_to_block(cont);
            fb.seal_block(cont);
            fb.ins().ireduce(types::I32, packed)
        };
    let write_float_bits =
        |fb: &mut FunctionBuilder, r: u16, bits: cranelift_codegen::ir::Value| {
            if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                let tag = fb.ins().iconst(types::I8, REG_TAG_FLOAT);
                fb.ins()
                    .store(MemFlags::trusted(), tag, tags_ptr, i32::from(r));
                let wide = fb.ins().uextend(types::I64, bits);
                fb.ins()
                    .store(MemFlags::trusted(), wide, words_ptr, i32::from(r) * 8);
            } else {
                let rr = fb.ins().iconst(types::I32, i64::from(r));
                fb.ins().call(set_float_bits_ref, &[env, rr, bits]);
            }
        };
    let flush_one = |fb: &mut FunctionBuilder, r: u16| {
        if let Some(var) = shadow[r as usize] {
            let value = fb.use_var(var);
            if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                let tag = fb.ins().iconst(types::I8, REG_TAG_INT);
                fb.ins()
                    .store(MemFlags::trusted(), tag, tags_ptr, i32::from(r));
                let wide = fb.ins().uextend(types::I64, value);
                fb.ins()
                    .store(MemFlags::trusted(), wide, words_ptr, i32::from(r) * 8);
            } else {
                let rr = fb.ins().iconst(types::I32, i64::from(r));
                fb.ins().call(set_ref, &[env, rr, value]);
            }
        }
        if let Some(var) = long_shadow[r as usize] {
            let value = fb.use_var(var);
            if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                let tag = fb.ins().iconst(types::I8, REG_TAG_LONG);
                let ri = i32::from(r);
                fb.ins().store(MemFlags::trusted(), tag, tags_ptr, ri);
                fb.ins().store(MemFlags::trusted(), tag, tags_ptr, ri + 1);
                fb.ins()
                    .store(MemFlags::trusted(), value, words_ptr, ri * 8);
                fb.ins()
                    .store(MemFlags::trusted(), value, words_ptr, (ri + 1) * 8);
            } else {
                let rr = fb.ins().iconst(types::I32, i64::from(r));
                fb.ins().call(set_long_ref, &[env, rr, value]);
            }
        }
    };
    let flush_all = |fb: &mut FunctionBuilder| {
        for (r, var) in shadow.iter().enumerate() {
            if let Some(var) = var {
                let value = fb.use_var(*var);
                if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                    let tag = fb.ins().iconst(types::I8, REG_TAG_INT);
                    fb.ins().store(MemFlags::trusted(), tag, tags_ptr, r as i32);
                    let wide = fb.ins().uextend(types::I64, value);
                    fb.ins()
                        .store(MemFlags::trusted(), wide, words_ptr, (r as i32) * 8);
                } else {
                    let rr = fb.ins().iconst(types::I32, r as i64);
                    fb.ins().call(set_ref, &[env, rr, value]);
                }
            }
        }
        for (r, var) in long_shadow.iter().enumerate() {
            if let Some(var) = var {
                let value = fb.use_var(*var);
                if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                    let tag = fb.ins().iconst(types::I8, REG_TAG_LONG);
                    let ri = r as i32;
                    fb.ins().store(MemFlags::trusted(), tag, tags_ptr, ri);
                    fb.ins().store(MemFlags::trusted(), tag, tags_ptr, ri + 1);
                    fb.ins()
                        .store(MemFlags::trusted(), value, words_ptr, ri * 8);
                    fb.ins()
                        .store(MemFlags::trusted(), value, words_ptr, (ri + 1) * 8);
                } else {
                    let rr = fb.ins().iconst(types::I32, r as i64);
                    fb.ins().call(set_long_ref, &[env, rr, value]);
                }
            }
        }
    };
    let reload = |fb: &mut FunctionBuilder, r: u16| {
        if let Some(var) = shadow[r as usize] {
            if let Some((_, words_ptr)) = frame_ptrs {
                let value =
                    fb.ins()
                        .load(types::I32, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
                fb.def_var(var, value);
            } else {
                let rr = fb.ins().iconst(types::I32, i64::from(r));
                let pcv = fb.ins().iconst(types::I32, 0);
                let call = fb.ins().call(get_ref, &[env, rr, pcv]);
                let packed = fb.inst_results(call)[0];
                let value = fb.ins().ireduce(types::I32, packed);
                fb.def_var(var, value);
            }
        }
    };
    let reload_wide = |fb: &mut FunctionBuilder, r: u16| {
        if let Some(var) = long_shadow[r as usize] {
            if let Some((_, words_ptr)) = frame_ptrs {
                let value =
                    fb.ins()
                        .load(types::I64, MemFlags::trusted(), words_ptr, i32::from(r) * 8);
                fb.def_var(var, value);
            } else {
                let rr = fb.ins().iconst(types::I32, i64::from(r));
                let pcv = fb.ins().iconst(types::I32, 0);
                let addr = fb.ins().stack_addr(ptr, status_slot, 0);
                let call = fb.ins().call(get_long_ref, &[env, rr, pcv, addr]);
                let value = fb.inst_results(call)[0];
                fb.def_var(var, value);
            }
        }
    };

    let op_pc = |op: &ObjectOp| -> u32 {
        match op {
            ObjectOp::IgetInt { pc, .. }
            | ObjectOp::IgetFloat { pc, .. }
            | ObjectOp::ArrayGet { pc, .. }
            | ObjectOp::ArrayGetInt { pc, .. }
            | ObjectOp::ArrayGetObject { pc, .. }
            | ObjectOp::ArrayGetWide { pc, .. }
            | ObjectOp::ArrayLength { pc, .. }
            | ObjectOp::ArraySet { pc, .. }
            | ObjectOp::ArraySetInt { pc, .. }
            | ObjectOp::ArraySetLong { pc, .. }
            | ObjectOp::ArraySetObject { pc, .. }
            | ObjectOp::IgetObject { pc, .. }
            | ObjectOp::IgetLong { pc, .. }
            | ObjectOp::CheckCast { pc, .. }
            | ObjectOp::CheckNonNull { pc, .. }
            | ObjectOp::CmpLong { pc, .. }
            | ObjectOp::LongCmpIntrinsic { pc, .. }
            | ObjectOp::FloatToIntIntrinsic { pc, .. }
            | ObjectOp::FloatUnOp { pc, .. }
            | ObjectOp::DoubleUnOp { pc, .. }
            | ObjectOp::EnumOrdinal { pc, .. }
            | ObjectOp::EnumCompareTo { pc, .. }
            | ObjectOp::IputField { pc, .. }
            | ObjectOp::IputInt { pc, .. }
            | ObjectOp::SgetInt { pc, .. }
            | ObjectOp::SgetFloat { pc, .. }
            | ObjectOp::SgetObject { pc, .. }
            | ObjectOp::SgetLong { pc, .. }
            | ObjectOp::MoveInt { pc, .. }
            | ObjectOp::MoveWide { pc, .. }
            | ObjectOp::IntDivRem { pc, .. }
            | ObjectOp::IntDivRemLit { pc, .. }
            | ObjectOp::FloatNeg { pc, .. }
            | ObjectOp::Invoke { pc }
            | ObjectOp::MoveResult { pc, .. }
            | ObjectOp::MoveResultInt { pc, .. }
            | ObjectOp::IntIntrinsic1 { pc, .. }
            | ObjectOp::IntIntrinsic2 { pc, .. }
            | ObjectOp::LongToIntIntrinsic { pc, .. }
            | ObjectOp::Return { pc, .. }
            | ObjectOp::IfCmp { pc, .. }
            | ObjectOp::IfCmpInt { pc, .. }
            | ObjectOp::IfZero { pc, .. }
            | ObjectOp::IfZeroInt { pc, .. }
            | ObjectOp::IfZeroRef { pc, .. }
            | ObjectOp::Switch { pc, .. }
            | ObjectOp::BinOpLit { pc, .. }
            | ObjectOp::UnOp { pc, .. }
            | ObjectOp::Bail { pc, .. }
            | ObjectOp::NewInstance { pc, .. }
            | ObjectOp::NewArray { pc, .. }
            | ObjectOp::ConstString { pc, .. }
            | ObjectOp::ConstClass { pc, .. }
            | ObjectOp::InstanceOf { pc, .. }
            | ObjectOp::LongShift { pc, .. }
            | ObjectOp::LongUnOp { pc, .. }
            | ObjectOp::IntToLong { pc, .. }
            | ObjectOp::LongToInt { pc, .. }
            | ObjectOp::FloatBits { pc, .. }
            | ObjectOp::BitsToFloat { pc, .. }
            | ObjectOp::FloatBinOp { pc, .. }
            | ObjectOp::DoubleBinOp { pc, .. }
            | ObjectOp::DoubleNeg { pc, .. }
            | ObjectOp::CmpFloat { pc, .. }
            | ObjectOp::CmpDouble { pc, .. }
            | ObjectOp::LongDivRem { pc, .. }
            | ObjectOp::SputField { pc, .. }
            | ObjectOp::FilledNewArray { pc, .. }
            | ObjectOp::FillArrayData { pc, .. }
            | ObjectOp::Convert { pc, .. } => *pc,
            _ => 0,
        }
    };

    let invoke_index_by_pc: crate::fxhash::FxHashMap<u32, u32> = invokes
        .iter()
        .enumerate()
        .map(|(idx, invoke)| (invoke.pc, idx as u32))
        .collect();
    let mut bb_objects_view: Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)> =
        None;
    let mut bb_arrays_view: Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)> =
        None;
    let mut bb_obj_hdr: HashMap<u16, (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)> =
        HashMap::new();
    let load_objects_view =
        |fb: &mut FunctionBuilder,
         heap_ptr: cranelift_codegen::ir::Value,
         cache: &mut Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)>|
         -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
            if let Some(pair) = *cache {
                return pair;
            }
            let objects_ptr = fb.ins().load(
                ptr,
                MemFlags::trusted(),
                heap_ptr,
                std::mem::offset_of!(JitHeapView, objects_ptr) as i32,
            );
            let objects_len = fb.ins().load(
                ptr,
                MemFlags::trusted(),
                heap_ptr,
                std::mem::offset_of!(JitHeapView, objects_len) as i32,
            );
            *cache = Some((objects_ptr, objects_len));
            (objects_ptr, objects_len)
        };
    let load_arrays_view =
        |fb: &mut FunctionBuilder,
         heap_ptr: cranelift_codegen::ir::Value,
         cache: &mut Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)>|
         -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
            if let Some(pair) = *cache {
                return pair;
            }
            let arrays_ptr = fb.ins().load(
                ptr,
                MemFlags::trusted(),
                heap_ptr,
                std::mem::offset_of!(JitHeapView, arrays_ptr) as i32,
            );
            let arrays_len = fb.ins().load(
                ptr,
                MemFlags::trusted(),
                heap_ptr,
                std::mem::offset_of!(JitHeapView, arrays_len) as i32,
            );
            *cache = Some((arrays_ptr, arrays_len));
            (arrays_ptr, arrays_len)
        };
    let load_obj_hdr =
        |fb: &mut FunctionBuilder,
         tags_ptr: cranelift_codegen::ir::Value,
         words_ptr: cranelift_codegen::ir::Value,
         heap_ptr: cranelift_codegen::ir::Value,
         obj_reg: u16,
         objs_cache: &mut Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)>,
         hdr_cache: &mut HashMap<
            u16,
            (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value),
        >|
         -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
            if let Some(&pair) = hdr_cache.get(&obj_reg) {
                return pair;
            }
            let (objects_ptr, objects_len) = load_objects_view(fb, heap_ptr, objs_cache);
            let obj_tag =
                fb.ins()
                    .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(obj_reg));
            let obj_id = fb
                .ins()
                .load(ptr, MemFlags::trusted(), words_ptr, i32::from(obj_reg) * 8);
            let obj_slot = fb.ins().band_imm(obj_id, OBJECT_SLOT_MASK as i64);
            let is_obj = fb.ins().icmp_imm(IntCC::Equal, obj_tag, REG_TAG_OBJECT);
            let in_objs = fb
                .ins()
                .icmp(IntCC::UnsignedLessThan, obj_slot, objects_len);
            let valid = fb.ins().band(is_obj, in_objs);
            let hdr_off = fb
                .ins()
                .imul_imm(obj_slot, std::mem::size_of::<JitObjectHeader>() as i64);
            let hdr_ptr = fb.ins().iadd(objects_ptr, hdr_off);
            hdr_cache.insert(obj_reg, (valid, hdr_ptr));
            (valid, hdr_ptr)
        };
    let lookup_field_ic = |fb: &mut FunctionBuilder,
                           field_caches_ptr: cranelift_codegen::ir::Value,
                           site: u32,
                           hdr_layout: cranelift_codegen::ir::Value,
                           slow_block: Block|
     -> cranelift_codegen::ir::Value {
        let cache_off = (site as i32) * (std::mem::size_of::<JitFieldCacheSlot>() as i32);
        let l0 = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            field_caches_ptr,
            cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout) as i32),
        );
        let s0 = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            field_caches_ptr,
            cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot) as i32),
        );
        let l1 = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            field_caches_ptr,
            cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout2) as i32),
        );
        let s1 = fb.ins().load(
            types::I32,
            MemFlags::trusted(),
            field_caches_ptr,
            cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot2) as i32),
        );
        let hit0 = fb.ins().icmp(IntCC::Equal, hdr_layout, l0);
        let hit1 = fb.ins().icmp(IntCC::Equal, hdr_layout, l1);
        let any_hit = fb.ins().bor(hit0, hit1);
        let matched_slot = fb.ins().select(hit0, s0, s1);
        let b_matched = fb.create_block();
        fb.ins().brif(any_hit, b_matched, &[], slow_block, &[]);

        fb.switch_to_block(b_matched);
        fb.seal_block(b_matched);
        matched_slot
    };
    let mut skip_next = false;
    let mut current_terminated = true;
    for (index, op) in ops.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if let Some(block) = op_block.get(&index) {
            if !current_terminated {
                fb.ins().jump(*block, &[]);
            }
            fb.switch_to_block(*block);
            current_terminated = false;
            bb_objects_view = None;
            bb_arrays_view = None;
            bb_obj_hdr.clear();
        }
        let pc = op_pc(op);
        match op {
            ObjectOp::Const { dst, literal } => {
                let v = fb.ins().iconst(types::I32, i64::from(*literal));
                write_reg(&mut fb, *dst, v);
            }
            ObjectOp::BinOp { dst, a, b, kind } => {
                let lhs = read_reg(&mut fb, *a, pc);
                let rhs = read_reg(&mut fb, *b, pc);
                let value = match kind {
                    JitBinOp::Add => fb.ins().iadd(lhs, rhs),
                    JitBinOp::Sub => fb.ins().isub(lhs, rhs),
                    JitBinOp::Mul => fb.ins().imul(lhs, rhs),
                    JitBinOp::And => fb.ins().band(lhs, rhs),
                    JitBinOp::Or => fb.ins().bor(lhs, rhs),
                    JitBinOp::Xor => fb.ins().bxor(lhs, rhs),
                    JitBinOp::Shl | JitBinOp::Shr | JitBinOp::Ushr => {
                        let mask = fb.ins().iconst(types::I32, 0x1f);
                        let amount = fb.ins().band(rhs, mask);
                        match kind {
                            JitBinOp::Shl => fb.ins().ishl(lhs, amount),
                            JitBinOp::Shr => fb.ins().sshr(lhs, amount),
                            _ => fb.ins().ushr(lhs, amount),
                        }
                    }
                };
                write_reg(&mut fb, *dst, value);
            }
            ObjectOp::LongConst { dst, value } => {
                let v = fb.ins().iconst(types::I64, *value);
                write_wide(&mut fb, *dst, v);
            }
            ObjectOp::LongBinOp { dst, a, b, kind } => {
                let lhs = read_wide(&mut fb, *a, pc);
                let rhs = read_wide(&mut fb, *b, pc);
                let value = match kind {
                    JitLongBinOp::Add => fb.ins().iadd(lhs, rhs),
                    JitLongBinOp::Sub => fb.ins().isub(lhs, rhs),
                    JitLongBinOp::Mul => fb.ins().imul(lhs, rhs),
                    JitLongBinOp::And => fb.ins().band(lhs, rhs),
                    JitLongBinOp::Or => fb.ins().bor(lhs, rhs),
                    JitLongBinOp::Xor => fb.ins().bxor(lhs, rhs),
                    JitLongBinOp::Min => fb.ins().smin(lhs, rhs),
                    JitLongBinOp::Max => fb.ins().smax(lhs, rhs),
                };
                write_wide(&mut fb, *dst, value);
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            ObjectOp::LongUnOp { dst, src, kind, .. } => {
                let operand = read_wide(&mut fb, *src, pc);
                let value = match kind {
                    JitUnOp::Neg => fb.ins().ineg(operand),
                    JitUnOp::Not => fb.ins().bnot(operand),
                    JitUnOp::Abs => fb.ins().iabs(operand),
                };
                write_wide(&mut fb, *dst, value);
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            ObjectOp::LongShift {
                dst,
                src,
                amount,
                kind,
                ..
            } => {
                let val = read_wide(&mut fb, *src, pc);
                let amt_i32 = read_reg(&mut fb, *amount, pc);
                let amt = fb.ins().uextend(types::I64, amt_i32);
                let mask = fb.ins().iconst(types::I64, 0x3f);
                let amt = fb.ins().band(amt, mask);
                let value = match kind {
                    JitShiftOp::Shl => fb.ins().ishl(val, amt),
                    JitShiftOp::Shr => fb.ins().sshr(val, amt),
                    JitShiftOp::Ushr => fb.ins().ushr(val, amt),
                    JitShiftOp::Rotl => fb.ins().rotl(val, amt),
                    JitShiftOp::Rotr => fb.ins().rotr(val, amt),
                };
                write_wide(&mut fb, *dst, value);
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            ObjectOp::MoveInt { dst, src, .. } => {
                let val = read_reg(&mut fb, *src, pc);
                write_reg(&mut fb, *dst, val);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::IntIntrinsic1 { dst, src, kind, .. } => {
                let val = read_reg(&mut fb, *src, pc);
                let out = match kind {
                    JitIntIntrinsic1::BitCount => fb.ins().popcnt(val),
                    JitIntIntrinsic1::Clz => fb.ins().clz(val),
                    JitIntIntrinsic1::Ctz => fb.ins().ctz(val),
                    // cite: libcore Integer.java#signum
                    JitIntIntrinsic1::Signum => {
                        let neg_v = fb.ins().ineg(val);
                        let s = fb.ins().sshr_imm(val, 31);
                        let p = fb.ins().ushr_imm(neg_v, 31);
                        fb.ins().bor(s, p)
                    }
                    // cite: libcore Integer.java#highestOneBit
                    JitIntIntrinsic1::HighestOneBit => {
                        let clz = fb.ins().clz(val);
                        let min_val = fb.ins().iconst(types::I32, i64::from(i32::MIN));
                        let shifted = fb.ins().ushr(min_val, clz);
                        fb.ins().band(val, shifted)
                    }
                    // cite: libcore Integer.java#lowestOneBit
                    JitIntIntrinsic1::LowestOneBit => {
                        let neg_v = fb.ins().ineg(val);
                        fb.ins().band(val, neg_v)
                    }
                    // cite: libcore Boolean.java#hashCode
                    JitIntIntrinsic1::BoolHashCode => {
                        let nz = fb.ins().icmp_imm(IntCC::NotEqual, val, 0);
                        let t = fb.ins().iconst(types::I32, 1231);
                        let f = fb.ins().iconst(types::I32, 1237);
                        fb.ins().select(nz, t, f)
                    }
                };
                write_reg(&mut fb, *dst, out);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::IntIntrinsic2 {
                dst, a, b, kind, ..
            } => {
                let lhs = read_reg(&mut fb, *a, pc);
                let rhs = read_reg(&mut fb, *b, pc);
                let out = match kind {
                    JitIntIntrinsic2::Rotl => fb.ins().rotl(lhs, rhs),
                    JitIntIntrinsic2::Rotr => fb.ins().rotr(lhs, rhs),
                    JitIntIntrinsic2::Min => fb.ins().smin(lhs, rhs),
                    JitIntIntrinsic2::Max => fb.ins().smax(lhs, rhs),
                    // cite: libcore Integer.java#compare
                    JitIntIntrinsic2::Compare => {
                        let gt = fb.ins().icmp(IntCC::SignedGreaterThan, lhs, rhs);
                        let lt = fb.ins().icmp(IntCC::SignedLessThan, lhs, rhs);
                        let gt_i = fb.ins().uextend(types::I32, gt);
                        let lt_i = fb.ins().uextend(types::I32, lt);
                        fb.ins().isub(gt_i, lt_i)
                    }
                };
                write_reg(&mut fb, *dst, out);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::LongToIntIntrinsic { dst, src, kind, .. } => {
                let val = read_wide(&mut fb, *src, pc);
                let out32 = match kind {
                    JitLongToIntIntrinsic::Ctz => {
                        let out64 = fb.ins().ctz(val);
                        fb.ins().ireduce(types::I32, out64)
                    }
                    JitLongToIntIntrinsic::Clz => {
                        let out64 = fb.ins().clz(val);
                        fb.ins().ireduce(types::I32, out64)
                    }
                    JitLongToIntIntrinsic::BitCount => {
                        let out64 = fb.ins().popcnt(val);
                        fb.ins().ireduce(types::I32, out64)
                    }
                    // cite: libcore Long.java#hashCode
                    JitLongToIntIntrinsic::HashCode => {
                        let hi = fb.ins().ushr_imm(val, 32);
                        let x = fb.ins().bxor(val, hi);
                        fb.ins().ireduce(types::I32, x)
                    }
                    // cite: libcore Long.java#signum
                    JitLongToIntIntrinsic::Signum => {
                        let neg_v = fb.ins().ineg(val);
                        let s = fb.ins().sshr_imm(val, 63);
                        let p = fb.ins().ushr_imm(neg_v, 63);
                        let r = fb.ins().bor(s, p);
                        fb.ins().ireduce(types::I32, r)
                    }
                    // cite: libcore Double.java#isNaN
                    JitLongToIntIntrinsic::DoubleIsNaN => {
                        let abs_mask = fb.ins().iconst(types::I64, 0x7fff_ffff_ffff_ffffu64 as i64);
                        let abs_bits = fb.ins().band(val, abs_mask);
                        let inf_bits = fb.ins().iconst(types::I64, 0x7ff0_0000_0000_0000u64 as i64);
                        let nan = fb
                            .ins()
                            .icmp(IntCC::UnsignedGreaterThan, abs_bits, inf_bits);
                        fb.ins().uextend(types::I32, nan)
                    }
                };
                write_reg(&mut fb, *dst, out32);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::LongCmpIntrinsic {
                dst,
                a,
                b,
                unsigned,
                ..
            } => {
                // cite: libcore Long.java#compare, compareUnsigned
                let lhs = read_wide(&mut fb, *a, pc);
                let rhs = read_wide(&mut fb, *b, pc);
                let (gt_cc, lt_cc) = if *unsigned {
                    (IntCC::UnsignedGreaterThan, IntCC::UnsignedLessThan)
                } else {
                    (IntCC::SignedGreaterThan, IntCC::SignedLessThan)
                };
                let gt = fb.ins().icmp(gt_cc, lhs, rhs);
                let lt = fb.ins().icmp(lt_cc, lhs, rhs);
                let gt_i = fb.ins().uextend(types::I32, gt);
                let lt_i = fb.ins().uextend(types::I32, lt);
                let out = fb.ins().isub(gt_i, lt_i);
                write_reg(&mut fb, *dst, out);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::FloatToIntIntrinsic { dst, src, kind, .. } => {
                let bits = read_float_bits(&mut fb, *src, pc);
                let out = match kind {
                    // cite: libcore Float.java#floatToIntBits, hashCode
                    JitFloatToIntIntrinsic::ToIntBits => {
                        let abs_bits = fb.ins().band_imm(bits, 0x7fff_ffff);
                        let nan =
                            fb.ins()
                                .icmp_imm(IntCC::UnsignedGreaterThan, abs_bits, 0x7f80_0000);
                        let canon = fb.ins().iconst(types::I32, 0x7fc0_0000);
                        fb.ins().select(nan, canon, bits)
                    }
                    // cite: libcore Float.java#isNaN
                    JitFloatToIntIntrinsic::IsNaN => {
                        let abs_bits = fb.ins().band_imm(bits, 0x7fff_ffff);
                        let nan =
                            fb.ins()
                                .icmp_imm(IntCC::UnsignedGreaterThan, abs_bits, 0x7f80_0000);
                        fb.ins().uextend(types::I32, nan)
                    }
                    // cite: libcore Float.java#isInfinite
                    JitFloatToIntIntrinsic::IsInfinite => {
                        let abs_bits = fb.ins().band_imm(bits, 0x7fff_ffff);
                        let inf = fb.ins().icmp_imm(IntCC::Equal, abs_bits, 0x7f80_0000);
                        fb.ins().uextend(types::I32, inf)
                    }
                    // cite: libcore Math.java#round
                    JitFloatToIntIntrinsic::Round => {
                        let f = fb.ins().bitcast(types::F32, MemFlags::new(), bits);
                        let half = fb.ins().f32const(0.5);
                        let shifted = fb.ins().fadd(f, half);
                        let floored = fb.ins().floor(shifted);
                        fb.ins().fcvt_to_sint_sat(types::I32, floored)
                    }
                };
                write_reg(&mut fb, *dst, out);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::FloatUnOp { dst, src, kind, .. } => {
                let bits = read_float_bits(&mut fb, *src, pc);
                let out = match kind {
                    // cite: libcore Math.java#abs
                    JitFloatUnOp::Abs => fb.ins().band_imm(bits, 0x7fff_ffff),
                };
                write_float_bits(&mut fb, *dst, out);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::DoubleUnOp { dst, src, kind, .. } => {
                let bits = read_wide(&mut fb, *src, pc);
                let out = match kind {
                    // cite: libcore Math.java#floor
                    JitDoubleUnOp::Floor => {
                        let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                        let r = fb.ins().floor(d);
                        fb.ins().bitcast(types::I64, MemFlags::new(), r)
                    }
                    // cite: libcore Math.java#ceil
                    JitDoubleUnOp::Ceil => {
                        let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                        let r = fb.ins().ceil(d);
                        fb.ins().bitcast(types::I64, MemFlags::new(), r)
                    }
                    // cite: libcore Math.java#sqrt
                    JitDoubleUnOp::Sqrt => {
                        let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                        let r = fb.ins().sqrt(d);
                        fb.ins().bitcast(types::I64, MemFlags::new(), r)
                    }
                    // cite: libcore Double.java#doubleToLongBits
                    JitDoubleUnOp::ToLongBits => {
                        let abs_mask = fb.ins().iconst(types::I64, 0x7fff_ffff_ffff_ffffu64 as i64);
                        let abs_bits = fb.ins().band(bits, abs_mask);
                        let inf_bits = fb.ins().iconst(types::I64, 0x7ff0_0000_0000_0000u64 as i64);
                        let nan = fb
                            .ins()
                            .icmp(IntCC::UnsignedGreaterThan, abs_bits, inf_bits);
                        let canon = fb.ins().iconst(types::I64, 0x7ff8_0000_0000_0000u64 as i64);
                        fb.ins().select(nan, canon, bits)
                    }
                };
                write_wide(&mut fb, *dst, out);
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            // cite: libcore Enum.java#ordinal
            ObjectOp::EnumOrdinal { dst, obj, .. } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let obj_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*obj));
                    let obj_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*obj) * 8);
                    let obj_slot = fb.ins().band_imm(obj_id, OBJECT_SLOT_MASK as i64);
                    let ords_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        heap_ptr,
                        std::mem::offset_of!(JitHeapView, enum_ordinals_ptr) as i32,
                    );
                    let ords_len = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        heap_ptr,
                        std::mem::offset_of!(JitHeapView, enum_ordinals_len) as i32,
                    );
                    let is_obj = fb.ins().icmp_imm(IntCC::Equal, obj_tag, REG_TAG_OBJECT);
                    let in_ords = fb.ins().icmp(IntCC::UnsignedLessThan, obj_slot, ords_len);
                    let pre_ok = fb.ins().band(is_obj, in_ords);
                    let b_load = fb.create_block();
                    let b_slow = fb.create_block();
                    fb.set_cold_block(b_slow);
                    let b_done = fb.create_block();
                    let result_val = fb.append_block_param(b_done, types::I32);
                    fb.ins().brif(pre_ok, b_load, &[], b_slow, &[]);

                    fb.switch_to_block(b_load);
                    fb.seal_block(b_load);
                    let ord_off = fb.ins().ishl_imm(obj_slot, 2);
                    let ord_addr = fb.ins().iadd(ords_ptr, ord_off);
                    let ord = fb.ins().load(types::I32, MemFlags::trusted(), ord_addr, 0);
                    let ord_ok = fb.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, ord, 0);
                    fb.ins().brif(ord_ok, b_done, &[ord.into()], b_slow, &[]);

                    fb.switch_to_block(b_slow);
                    fb.seal_block(b_slow);
                    guard_direct_slow(&mut fb);
                    let o = reg(&mut fb, *obj);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(enum_ordinal_ref, &[env, o, pcv]);
                    let res64 = fb.inst_results(call)[0];
                    let err = fb.ins().icmp_imm(IntCC::SignedLessThan, res64, 0);
                    let b_bail = fb.create_block();
                    fb.set_cold_block(b_bail);
                    let b_slow_ok = fb.create_block();
                    fb.ins().brif(err, b_bail, &[], b_slow_ok, &[]);

                    fb.switch_to_block(b_bail);
                    fb.seal_block(b_bail);
                    emit_bail_jump(&mut fb, pc);

                    fb.switch_to_block(b_slow_ok);
                    fb.seal_block(b_slow_ok);
                    let slow_ord = fb.ins().ireduce(types::I32, res64);
                    fb.ins().jump(b_done, &[slow_ord.into()]);

                    fb.switch_to_block(b_done);
                    fb.seal_block(b_done);
                    write_reg(&mut fb, *dst, result_val);
                } else {
                    let o = reg(&mut fb, *obj);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(enum_ordinal_ref, &[env, o, pcv]);
                    let res64 = fb.inst_results(call)[0];
                    let err = fb.ins().icmp_imm(IntCC::SignedLessThan, res64, 0);
                    let b_bail = fb.create_block();
                    fb.set_cold_block(b_bail);
                    let b_ok = fb.create_block();
                    fb.ins().brif(err, b_bail, &[], b_ok, &[]);
                    fb.switch_to_block(b_bail);
                    fb.seal_block(b_bail);
                    emit_bail_jump(&mut fb, pc);
                    fb.switch_to_block(b_ok);
                    fb.seal_block(b_ok);
                    let ord = fb.ins().ireduce(types::I32, res64);
                    write_reg(&mut fb, *dst, ord);
                }
                bb_obj_hdr.remove(dst);
            }
            // cite: libcore Enum.java#compareTo
            ObjectOp::EnumCompareTo { dst, a, b, .. } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let a_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*a));
                    let b_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*b));
                    let a_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*a) * 8);
                    let a_slot = fb.ins().band_imm(a_id, OBJECT_SLOT_MASK as i64);
                    let b_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*b) * 8);
                    let b_slot = fb.ins().band_imm(b_id, OBJECT_SLOT_MASK as i64);
                    let (objects_ptr, objects_len) =
                        load_objects_view(&mut fb, heap_ptr, &mut bb_objects_view);
                    let ords_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        heap_ptr,
                        std::mem::offset_of!(JitHeapView, enum_ordinals_ptr) as i32,
                    );
                    let ords_len = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        heap_ptr,
                        std::mem::offset_of!(JitHeapView, enum_ordinals_len) as i32,
                    );
                    let a_obj = fb.ins().icmp_imm(IntCC::Equal, a_tag, REG_TAG_OBJECT);
                    let b_obj = fb.ins().icmp_imm(IntCC::Equal, b_tag, REG_TAG_OBJECT);
                    let a_in_obj = fb.ins().icmp(IntCC::UnsignedLessThan, a_slot, objects_len);
                    let b_in_obj = fb.ins().icmp(IntCC::UnsignedLessThan, b_slot, objects_len);
                    let a_in_ord = fb.ins().icmp(IntCC::UnsignedLessThan, a_slot, ords_len);
                    let b_in_ord = fb.ins().icmp(IntCC::UnsignedLessThan, b_slot, ords_len);
                    let p0 = fb.ins().band(a_obj, b_obj);
                    let p1 = fb.ins().band(a_in_obj, b_in_obj);
                    let p2 = fb.ins().band(a_in_ord, b_in_ord);
                    let p01 = fb.ins().band(p0, p1);
                    let pre_ok = fb.ins().band(p01, p2);
                    let b_check = fb.create_block();
                    let b_slow = fb.create_block();
                    fb.set_cold_block(b_slow);
                    let b_done = fb.create_block();
                    fb.ins().brif(pre_ok, b_check, &[], b_slow, &[]);

                    fb.switch_to_block(b_check);
                    fb.seal_block(b_check);
                    let a_hoff = fb
                        .ins()
                        .imul_imm(a_slot, std::mem::size_of::<JitObjectHeader>() as i64);
                    let a_hptr = fb.ins().iadd(objects_ptr, a_hoff);
                    let a_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        a_hptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let b_hoff = fb
                        .ins()
                        .imul_imm(b_slot, std::mem::size_of::<JitObjectHeader>() as i64);
                    let b_hptr = fb.ins().iadd(objects_ptr, b_hoff);
                    let b_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        b_hptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let a_ooff = fb.ins().ishl_imm(a_slot, 2);
                    let a_oaddr = fb.ins().iadd(ords_ptr, a_ooff);
                    let a_ord = fb.ins().load(types::I32, MemFlags::trusted(), a_oaddr, 0);
                    let b_ooff = fb.ins().ishl_imm(b_slot, 2);
                    let b_oaddr = fb.ins().iadd(ords_ptr, b_ooff);
                    let b_ord = fb.ins().load(types::I32, MemFlags::trusted(), b_oaddr, 0);
                    let same_cls = fb.ins().icmp(IntCC::Equal, a_layout, b_layout);
                    let both_nonneg = fb.ins().bor(a_ord, b_ord);
                    let ords_ok =
                        fb.ins()
                            .icmp_imm(IntCC::SignedGreaterThanOrEqual, both_nonneg, 0);
                    let fast_ok = fb.ins().band(same_cls, ords_ok);
                    let b_fast = fb.create_block();
                    fb.ins().brif(fast_ok, b_fast, &[], b_slow, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let diff = fb.ins().isub(a_ord, b_ord);
                    write_reg(&mut fb, *dst, diff);
                    fb.ins().jump(b_done, &[]);

                    fb.switch_to_block(b_slow);
                    fb.seal_block(b_slow);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let ra = reg(&mut fb, *a);
                    let rb = reg(&mut fb, *b);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(enum_compare_to_ref, &[env, d, ra, rb, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                    fb.ins().jump(b_done, &[]);

                    fb.switch_to_block(b_done);
                    fb.seal_block(b_done);
                } else {
                    let d = reg(&mut fb, *dst);
                    let ra = reg(&mut fb, *a);
                    let rb = reg(&mut fb, *b);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(enum_compare_to_ref, &[env, d, ra, rb, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::CheckNonNull {
                reg: target_reg, ..
            } => {
                if let Some((tags_ptr, _)) = frame_ptrs {
                    let tag = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        tags_ptr,
                        i32::from(*target_reg),
                    );
                    let ok =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, tag, REG_TAG_STRING);
                    let cont = fb.create_block();
                    let bail_block = fb.create_block();
                    fb.set_cold_block(bail_block);
                    fb.ins().brif(ok, cont, &[], bail_block, &[]);
                    fb.switch_to_block(bail_block);
                    fb.seal_block(bail_block);
                    emit_bail_jump(&mut fb, pc);
                    fb.switch_to_block(cont);
                    fb.seal_block(cont);
                } else {
                    emit_bail_jump(&mut fb, pc);
                    current_terminated = true;
                }
            }
            ObjectOp::IntToLong { dst, src, .. } => {
                let v_i32 = read_reg(&mut fb, *src, pc);
                let v = fb.ins().sextend(types::I64, v_i32);
                write_wide(&mut fb, *dst, v);
            }
            ObjectOp::LongToInt { dst, src, .. } => {
                let v = read_wide(&mut fb, *src, pc);
                let v_i32 = fb.ins().ireduce(types::I32, v);
                write_reg(&mut fb, *dst, v_i32);
            }
            ObjectOp::FloatBits { dst, src, .. } => {
                let bits = read_float_bits(&mut fb, *src, pc);
                write_reg(&mut fb, *dst, bits);
            }
            ObjectOp::BitsToFloat { dst, src, .. } => {
                let bits = read_reg(&mut fb, *src, pc);
                write_float_bits(&mut fb, *dst, bits);
            }
            // cite: art interpreter_switch_impl-inl.h#ADD_FLOAT, SUB_FLOAT, MUL_FLOAT, DIV_FLOAT, REM_FLOAT
            ObjectOp::FloatBinOp {
                dst, a, b, kind, ..
            } => {
                let a_bits = read_float_bits(&mut fb, *a, pc);
                let b_bits = read_float_bits(&mut fb, *b, pc);
                let af = fb.ins().bitcast(types::F32, MemFlags::new(), a_bits);
                let bf = fb.ins().bitcast(types::F32, MemFlags::new(), b_bits);
                let rf = match kind {
                    JitFloatOp::Add => fb.ins().fadd(af, bf),
                    JitFloatOp::Sub => fb.ins().fsub(af, bf),
                    JitFloatOp::Mul => fb.ins().fmul(af, bf),
                    JitFloatOp::Div => fb.ins().fdiv(af, bf),
                    JitFloatOp::Rem => {
                        let call = fb.ins().call(frem_ref, &[af, bf]);
                        fb.inst_results(call)[0]
                    }
                    // cite: libcore Math.java#min, max
                    JitFloatOp::Min => fb.ins().fmin(af, bf),
                    JitFloatOp::Max => fb.ins().fmax(af, bf),
                };
                let r_bits = fb.ins().bitcast(types::I32, MemFlags::new(), rf);
                write_float_bits(&mut fb, *dst, r_bits);
            }
            // cite: art interpreter_switch_impl-inl.h#ADD_DOUBLE, SUB_DOUBLE, MUL_DOUBLE, DIV_DOUBLE, REM_DOUBLE
            ObjectOp::DoubleBinOp {
                dst, a, b, kind, ..
            } => {
                let a_bits = read_wide(&mut fb, *a, pc);
                let b_bits = read_wide(&mut fb, *b, pc);
                let ad = fb.ins().bitcast(types::F64, MemFlags::new(), a_bits);
                let bd = fb.ins().bitcast(types::F64, MemFlags::new(), b_bits);
                let rd = match kind {
                    JitFloatOp::Add => fb.ins().fadd(ad, bd),
                    JitFloatOp::Sub => fb.ins().fsub(ad, bd),
                    JitFloatOp::Mul => fb.ins().fmul(ad, bd),
                    JitFloatOp::Div => fb.ins().fdiv(ad, bd),
                    JitFloatOp::Rem => {
                        let call = fb.ins().call(drem_ref, &[ad, bd]);
                        fb.inst_results(call)[0]
                    }
                    // cite: libcore Math.java#min, max
                    JitFloatOp::Min => fb.ins().fmin(ad, bd),
                    JitFloatOp::Max => fb.ins().fmax(ad, bd),
                };
                let r_bits = fb.ins().bitcast(types::I64, MemFlags::new(), rd);
                write_wide(&mut fb, *dst, r_bits);
            }
            // cite: art interpreter_switch_impl-inl.h#NEG_DOUBLE
            ObjectOp::DoubleNeg { dst, src, .. } => {
                let bits = read_wide(&mut fb, *src, pc);
                let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                let neg = fb.ins().fneg(d);
                let neg_bits = fb.ins().bitcast(types::I64, MemFlags::new(), neg);
                write_wide(&mut fb, *dst, neg_bits);
            }
            ObjectOp::CmpFloat {
                dst, a, b, bias, ..
            } => {
                let a_bits = read_float_bits(&mut fb, *a, pc);
                let b_bits = read_float_bits(&mut fb, *b, pc);
                let af = fb.ins().bitcast(types::F32, MemFlags::new(), a_bits);
                let bf = fb.ins().bitcast(types::F32, MemFlags::new(), b_bits);
                let unordered = fb.ins().fcmp(FloatCC::Unordered, af, bf);
                let greater = fb.ins().fcmp(FloatCC::GreaterThan, af, bf);
                let equal = fb.ins().fcmp(FloatCC::Equal, af, bf);
                let one = fb.ins().iconst(types::I32, 1);
                let zero = fb.ins().iconst(types::I32, 0);
                let minus_one = fb.ins().iconst(types::I32, -1);
                let ordered = fb.ins().select(greater, one, minus_one);
                let ordered = fb.ins().select(equal, zero, ordered);
                let nan_value = match bias {
                    JitFloatCmpBias::Less => minus_one,
                    JitFloatCmpBias::Greater => one,
                };
                let value = fb.ins().select(unordered, nan_value, ordered);
                write_reg(&mut fb, *dst, value);
            }
            // cite: art interpreter_switch_impl-inl.h#CMPL_DOUBLE, CMPG_DOUBLE
            ObjectOp::CmpDouble {
                dst, a, b, bias, ..
            } => {
                let a_bits = read_wide(&mut fb, *a, pc);
                let b_bits = read_wide(&mut fb, *b, pc);
                let ad = fb.ins().bitcast(types::F64, MemFlags::new(), a_bits);
                let bd = fb.ins().bitcast(types::F64, MemFlags::new(), b_bits);
                let unordered = fb.ins().fcmp(FloatCC::Unordered, ad, bd);
                let greater = fb.ins().fcmp(FloatCC::GreaterThan, ad, bd);
                let equal = fb.ins().fcmp(FloatCC::Equal, ad, bd);
                let one = fb.ins().iconst(types::I32, 1);
                let zero = fb.ins().iconst(types::I32, 0);
                let minus_one = fb.ins().iconst(types::I32, -1);
                let ordered = fb.ins().select(greater, one, minus_one);
                let ordered = fb.ins().select(equal, zero, ordered);
                let nan_value = match bias {
                    JitFloatCmpBias::Less => minus_one,
                    JitFloatCmpBias::Greater => one,
                };
                let value = fb.ins().select(unordered, nan_value, ordered);
                write_reg(&mut fb, *dst, value);
            }
            // cite: art interpreter_switch_impl-inl.h#DIV_LONG, REM_LONG
            ObjectOp::LongDivRem {
                dst, a, b, is_rem, ..
            } => {
                let lhs = read_wide(&mut fb, *a, pc);
                let rhs = read_wide(&mut fb, *b, pc);
                let is_zero = fb.ins().icmp_imm(IntCC::Equal, rhs, 0);
                let bail_block = fb.create_block();
                fb.set_cold_block(bail_block);
                let nz_block = fb.create_block();
                let overflow_block = fb.create_block();
                let normal_block = fb.create_block();
                let join_block = fb.create_block();
                let result_val = fb.append_block_param(join_block, types::I64);

                fb.ins().brif(is_zero, bail_block, &[], nz_block, &[]);

                fb.switch_to_block(bail_block);
                fb.seal_block(bail_block);
                emit_bail_jump(&mut fb, pc);

                fb.switch_to_block(nz_block);
                fb.seal_block(nz_block);
                let is_min = fb.ins().icmp_imm(IntCC::Equal, lhs, i64::MIN);
                let is_neg1 = fb.ins().icmp_imm(IntCC::Equal, rhs, -1);
                let is_overflow = fb.ins().band(is_min, is_neg1);
                fb.ins()
                    .brif(is_overflow, overflow_block, &[], normal_block, &[]);

                fb.switch_to_block(overflow_block);
                fb.seal_block(overflow_block);
                let ov_val = fb
                    .ins()
                    .iconst(types::I64, if *is_rem { 0 } else { i64::MIN });
                fb.ins().jump(join_block, &[ov_val.into()]);

                fb.switch_to_block(normal_block);
                fb.seal_block(normal_block);
                let q = if *is_rem {
                    fb.ins().srem(lhs, rhs)
                } else {
                    fb.ins().sdiv(lhs, rhs)
                };
                fb.ins().jump(join_block, &[q.into()]);

                fb.switch_to_block(join_block);
                fb.seal_block(join_block);
                write_wide(&mut fb, *dst, result_val);
            }
            // cite: art interpreter_switch_impl-inl.h#INT_TO_DOUBLE, LONG_TO_FLOAT, LONG_TO_DOUBLE, FLOAT_TO_LONG, FLOAT_TO_DOUBLE, DOUBLE_TO_INT, DOUBLE_TO_LONG, DOUBLE_TO_FLOAT
            ObjectOp::Convert { dst, src, kind, .. } => match kind {
                JitConvKind::IntToFloat => {
                    let v = read_reg(&mut fb, *src, pc);
                    let f = fb.ins().fcvt_from_sint(types::F32, v);
                    let bits = fb.ins().bitcast(types::I32, MemFlags::new(), f);
                    write_float_bits(&mut fb, *dst, bits);
                }
                JitConvKind::IntToDouble => {
                    let v = read_reg(&mut fb, *src, pc);
                    let d = fb.ins().fcvt_from_sint(types::F64, v);
                    let bits = fb.ins().bitcast(types::I64, MemFlags::new(), d);
                    write_wide(&mut fb, *dst, bits);
                }
                JitConvKind::LongToFloat => {
                    let v = read_wide(&mut fb, *src, pc);
                    let f = fb.ins().fcvt_from_sint(types::F32, v);
                    let bits = fb.ins().bitcast(types::I32, MemFlags::new(), f);
                    write_float_bits(&mut fb, *dst, bits);
                }
                JitConvKind::LongToDouble => {
                    let v = read_wide(&mut fb, *src, pc);
                    let d = fb.ins().fcvt_from_sint(types::F64, v);
                    let bits = fb.ins().bitcast(types::I64, MemFlags::new(), d);
                    write_wide(&mut fb, *dst, bits);
                }
                JitConvKind::FloatToInt => {
                    let bits = read_float_bits(&mut fb, *src, pc);
                    let f = fb.ins().bitcast(types::F32, MemFlags::new(), bits);
                    let i = fb.ins().fcvt_to_sint_sat(types::I32, f);
                    write_reg(&mut fb, *dst, i);
                }
                JitConvKind::FloatToLong => {
                    let bits = read_float_bits(&mut fb, *src, pc);
                    let f = fb.ins().bitcast(types::F32, MemFlags::new(), bits);
                    let l = fb.ins().fcvt_to_sint_sat(types::I64, f);
                    write_wide(&mut fb, *dst, l);
                }
                JitConvKind::FloatToDouble => {
                    let bits = read_float_bits(&mut fb, *src, pc);
                    let f = fb.ins().bitcast(types::F32, MemFlags::new(), bits);
                    let d = fb.ins().fpromote(types::F64, f);
                    let out = fb.ins().bitcast(types::I64, MemFlags::new(), d);
                    write_wide(&mut fb, *dst, out);
                }
                JitConvKind::DoubleToInt => {
                    let bits = read_wide(&mut fb, *src, pc);
                    let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                    let i = fb.ins().fcvt_to_sint_sat(types::I32, d);
                    write_reg(&mut fb, *dst, i);
                }
                JitConvKind::DoubleToLong => {
                    let bits = read_wide(&mut fb, *src, pc);
                    let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                    let l = fb.ins().fcvt_to_sint_sat(types::I64, d);
                    write_wide(&mut fb, *dst, l);
                }
                JitConvKind::DoubleToFloat => {
                    let bits = read_wide(&mut fb, *src, pc);
                    let d = fb.ins().bitcast(types::F64, MemFlags::new(), bits);
                    let f = fb.ins().fdemote(types::F32, d);
                    let out = fb.ins().bitcast(types::I32, MemFlags::new(), f);
                    write_float_bits(&mut fb, *dst, out);
                }
                JitConvKind::IntToByte => {
                    let v = read_reg(&mut fb, *src, pc);
                    let r = fb.ins().ireduce(types::I8, v);
                    let ext = fb.ins().sextend(types::I32, r);
                    write_reg(&mut fb, *dst, ext);
                }
                JitConvKind::IntToChar => {
                    let v = read_reg(&mut fb, *src, pc);
                    let masked = fb.ins().band_imm(v, 0xffff);
                    write_reg(&mut fb, *dst, masked);
                }
                JitConvKind::IntToShort => {
                    let v = read_reg(&mut fb, *src, pc);
                    let r = fb.ins().ireduce(types::I16, v);
                    let ext = fb.ins().sextend(types::I32, r);
                    write_reg(&mut fb, *dst, ext);
                }
            },
            ObjectOp::BinOpLit {
                dst,
                src,
                literal,
                kind,
                ..
            } => {
                let lhs = read_reg(&mut fb, *src, pc);
                let lit = fb.ins().iconst(types::I32, i64::from(*literal));
                let value = match kind {
                    JitLitOp::Add => fb.ins().iadd(lhs, lit),
                    JitLitOp::RSub => fb.ins().isub(lit, lhs),
                    JitLitOp::Mul => fb.ins().imul(lhs, lit),
                    JitLitOp::And => fb.ins().band(lhs, lit),
                    JitLitOp::Or => fb.ins().bor(lhs, lit),
                    JitLitOp::Xor => fb.ins().bxor(lhs, lit),
                    JitLitOp::Shl => {
                        let amount = fb.ins().iconst(types::I32, i64::from(*literal & 0x1f));
                        fb.ins().ishl(lhs, amount)
                    }
                    JitLitOp::Shr => {
                        let amount = fb.ins().iconst(types::I32, i64::from(*literal & 0x1f));
                        fb.ins().sshr(lhs, amount)
                    }
                    JitLitOp::Ushr => {
                        let amount = fb.ins().iconst(types::I32, i64::from(*literal & 0x1f));
                        fb.ins().ushr(lhs, amount)
                    }
                };
                write_reg(&mut fb, *dst, value);
            }
            ObjectOp::UnOp { dst, src, kind, .. } => {
                let operand = read_reg(&mut fb, *src, pc);
                let value = match kind {
                    JitUnOp::Neg => fb.ins().ineg(operand),
                    JitUnOp::Not => fb.ins().bnot(operand),
                    JitUnOp::Abs => fb.ins().iabs(operand),
                };
                write_reg(&mut fb, *dst, value);
            }
            ObjectOp::IgetInt {
                dst,
                obj,
                field_index,
                ..
            }
            | ObjectOp::IgetFloat {
                dst,
                obj,
                field_index,
                ..
            } => {
                let is_float = matches!(op, ObjectOp::IgetFloat { .. });
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let (valid, hdr_ptr) = load_obj_hdr(
                        &mut fb,
                        tags_ptr,
                        words_ptr,
                        heap_ptr,
                        *obj,
                        &mut bb_objects_view,
                        &mut bb_obj_hdr,
                    );
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(valid, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let slot =
                        lookup_field_ic(&mut fb, field_caches_ptr, site, hdr_layout, slow_block);
                    let hdr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, len) as i32,
                    );
                    let slot_ok = fb.ins().icmp(IntCC::UnsignedLessThan, slot, hdr_len);
                    let b_tag = fb.create_block();
                    fb.ins().brif(slot_ok, b_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_tag);
                    fb.seal_block(b_tag);
                    let obj_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, tags) as i32,
                    );
                    let slot_ext = fb.ins().uextend(ptr, slot);
                    let tag_addr = fb.ins().iadd(obj_tags_ptr, slot_ext);
                    let ftag = fb.ins().load(types::I8, MemFlags::trusted(), tag_addr, 0);
                    let tag_ok = if is_float {
                        fb.ins().icmp_imm(IntCC::Equal, ftag, REG_TAG_FLOAT)
                    } else if shadow[*dst as usize].is_some() {
                        fb.ins().icmp_imm(IntCC::Equal, ftag, REG_TAG_INT)
                    } else {
                        let is_int = fb.ins().icmp_imm(IntCC::Equal, ftag, REG_TAG_INT);
                        let is_flt = fb.ins().icmp_imm(IntCC::Equal, ftag, REG_TAG_FLOAT);
                        fb.ins().bor(is_int, is_flt)
                    };
                    let b_fast = fb.create_block();
                    fb.ins().brif(tag_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let obj_words_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, words) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(slot_ext, 3);
                    let word_addr = fb.ins().iadd(obj_words_ptr, word_off);
                    if shadow[*dst as usize].is_some() {
                        let fval = fb.ins().load(types::I32, MemFlags::trusted(), word_addr, 0);
                        write_reg(&mut fb, *dst, fval);
                    } else {
                        let fword = fb.ins().load(types::I64, MemFlags::trusted(), word_addr, 0);
                        fb.ins()
                            .store(MemFlags::trusted(), ftag, tags_ptr, i32::from(*dst));
                        fb.ins()
                            .store(MemFlags::trusted(), fword, words_ptr, i32::from(*dst) * 8);
                    }
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iget_ref, &[env, d, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    if shadow[*dst as usize].is_some() {
                        let rtag = fb.ins().load(
                            types::I8,
                            MemFlags::trusted(),
                            tags_ptr,
                            i32::from(*dst),
                        );
                        let is_int = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_INT);
                        let b_ok = fb.create_block();
                        let b_bail = fb.create_block();
                        fb.set_cold_block(b_bail);
                        fb.ins().brif(is_int, b_ok, &[], b_bail, &[]);
                        fb.switch_to_block(b_bail);
                        fb.seal_block(b_bail);
                        emit_bail_jump(&mut fb, pc);
                        fb.switch_to_block(b_ok);
                        fb.seal_block(b_ok);
                    }
                    reload(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iget_ref, &[env, d, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::ArrayGet {
                dst, array, index, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let b_kind = fb.create_block();
                    fb.ins().brif(in_bounds, b_kind, &[], slow_block, &[]);

                    fb.switch_to_block(b_kind);
                    fb.seal_block(b_kind);
                    let is_int_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_INT));
                    let b_fast_int = fb.create_block();
                    let b_try_obj = fb.create_block();
                    fb.ins().brif(is_int_arr, b_fast_int, &[], b_try_obj, &[]);

                    fb.switch_to_block(b_fast_int);
                    fb.seal_block(b_fast_int);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 2);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    let elem = fb.ins().load(types::I32, MemFlags::trusted(), elem_addr, 0);
                    let int_tag = fb.ins().iconst(types::I8, REG_TAG_INT);
                    fb.ins()
                        .store(MemFlags::trusted(), int_tag, tags_ptr, i32::from(*dst));
                    let elem_wide = fb.ins().uextend(types::I64, elem);
                    fb.ins().store(
                        MemFlags::trusted(),
                        elem_wide,
                        words_ptr,
                        i32::from(*dst) * 8,
                    );
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(b_try_obj);
                    fb.seal_block(b_try_obj);
                    let is_obj_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_OBJECT));
                    let b_obj_tag = fb.create_block();
                    fb.ins().brif(is_obj_arr, b_obj_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_obj_tag);
                    fb.seal_block(b_obj_tag);
                    let arr_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, tags) as i32,
                    );
                    let idx_ext_obj = fb.ins().uextend(ptr, idx_u32);
                    let etag_addr = fb.ins().iadd(arr_tags_ptr, idx_ext_obj);
                    let etag = fb.ins().load(types::I8, MemFlags::trusted(), etag_addr, 0);
                    let e_null = fb.ins().icmp_imm(IntCC::Equal, etag, REG_TAG_NULL);
                    let e_shift = fb.ins().iadd_imm(etag, -REG_TAG_FLOAT);
                    let e_flt_ref = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, e_shift, 3);
                    let e_ok = fb.ins().bor(e_null, e_flt_ref);
                    let b_fast_obj = fb.create_block();
                    fb.ins().brif(e_ok, b_fast_obj, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast_obj);
                    fb.seal_block(b_fast_obj);
                    let obj_data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(idx_ext_obj, 3);
                    let word_addr = fb.ins().iadd(obj_data_ptr, word_off);
                    let eword = fb.ins().load(types::I64, MemFlags::trusted(), word_addr, 0);
                    fb.ins()
                        .store(MemFlags::trusted(), etag, tags_ptr, i32::from(*dst));
                    fb.ins()
                        .store(MemFlags::trusted(), eword, words_ptr, i32::from(*dst) * 8);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::ArrayGetInt {
                dst, array, index, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let is_int_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_INT));
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let fast_ok = fb.ins().band(is_int_arr, in_bounds);
                    let b_fast = fb.create_block();
                    fb.ins().brif(fast_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 2);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    let elem = fb.ins().load(types::I32, MemFlags::trusted(), elem_addr, 0);
                    write_reg(&mut fb, *dst, elem);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    if shadow[*dst as usize].is_some() {
                        let rtag = fb.ins().load(
                            types::I8,
                            MemFlags::trusted(),
                            tags_ptr,
                            i32::from(*dst),
                        );
                        let is_int = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_INT);
                        let is_flt = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_FLOAT);
                        let is_32 = fb.ins().bor(is_int, is_flt);
                        let b_ok = fb.create_block();
                        let b_bail = fb.create_block();
                        fb.set_cold_block(b_bail);
                        fb.ins().brif(is_32, b_ok, &[], b_bail, &[]);
                        fb.switch_to_block(b_bail);
                        fb.seal_block(b_bail);
                        emit_bail_jump(&mut fb, pc);
                        fb.switch_to_block(b_ok);
                        fb.seal_block(b_ok);
                    }
                    reload(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::ArrayGetObject {
                dst, array, index, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let is_obj_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_OBJECT));
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let hdr_ok = fb.ins().band(is_obj_arr, in_bounds);
                    let b_obj_tag = fb.create_block();
                    fb.ins().brif(hdr_ok, b_obj_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_obj_tag);
                    fb.seal_block(b_obj_tag);
                    let arr_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, tags) as i32,
                    );
                    let idx_ext_obj = fb.ins().uextend(ptr, idx_u32);
                    let etag_addr = fb.ins().iadd(arr_tags_ptr, idx_ext_obj);
                    let etag = fb.ins().load(types::I8, MemFlags::trusted(), etag_addr, 0);
                    let e_null = fb.ins().icmp_imm(IntCC::Equal, etag, REG_TAG_NULL);
                    let e_shift = fb.ins().iadd_imm(etag, -REG_TAG_STRING);
                    let e_ref = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, e_shift, 2);
                    let e_ok = fb.ins().bor(e_null, e_ref);
                    let b_fast_obj = fb.create_block();
                    fb.ins().brif(e_ok, b_fast_obj, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast_obj);
                    fb.seal_block(b_fast_obj);
                    let obj_data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(idx_ext_obj, 3);
                    let word_addr = fb.ins().iadd(obj_data_ptr, word_off);
                    let eword = fb.ins().load(types::I64, MemFlags::trusted(), word_addr, 0);
                    fb.ins()
                        .store(MemFlags::trusted(), etag, tags_ptr, i32::from(*dst));
                    fb.ins()
                        .store(MemFlags::trusted(), eword, words_ptr, i32::from(*dst) * 8);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::ArrayGetWide {
                dst, array, index, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let kind_ok = fb
                        .ins()
                        .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_LONG));
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let fast_ok = fb.ins().band(kind_ok, in_bounds);
                    let b_fast = fb.create_block();
                    fb.ins().brif(fast_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 3);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    let elem = fb.ins().load(types::I64, MemFlags::trusted(), elem_addr, 0);
                    write_wide(&mut fb, *dst, elem);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_wide_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    if long_shadow[*dst as usize].is_some() {
                        let rtag = fb.ins().load(
                            types::I8,
                            MemFlags::trusted(),
                            tags_ptr,
                            i32::from(*dst),
                        );
                        let is_long = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_LONG);
                        let b_ok = fb.create_block();
                        let b_bail = fb.create_block();
                        fb.set_cold_block(b_bail);
                        fb.ins().brif(is_long, b_ok, &[], b_bail, &[]);
                        fb.switch_to_block(b_bail);
                        fb.seal_block(b_bail);
                        emit_bail_jump(&mut fb, pc);
                        fb.switch_to_block(b_ok);
                        fb.seal_block(b_ok);
                    }
                    reload_wide(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aget_wide_ref, &[env, d, a, i, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload_wide(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            ObjectOp::MoveWide { dst, src, .. } => {
                let val = read_wide(&mut fb, *src, pc);
                write_wide(&mut fb, *dst, val);
            }
            // cite: art interpreter_switch_impl-inl.h#DIV_INT, REM_INT
            ObjectOp::IntDivRem {
                dst, a, b, is_rem, ..
            } => {
                let lhs = read_reg(&mut fb, *a, pc);
                let rhs = read_reg(&mut fb, *b, pc);
                let is_zero = fb.ins().icmp_imm(IntCC::Equal, rhs, 0);
                let bail_block = fb.create_block();
                fb.set_cold_block(bail_block);
                let nz_block = fb.create_block();
                let overflow_block = fb.create_block();
                let normal_block = fb.create_block();
                let join_block = fb.create_block();
                let result_val = fb.append_block_param(join_block, types::I32);

                fb.ins().brif(is_zero, bail_block, &[], nz_block, &[]);

                fb.switch_to_block(bail_block);
                fb.seal_block(bail_block);
                emit_bail_jump(&mut fb, pc);

                fb.switch_to_block(nz_block);
                fb.seal_block(nz_block);
                let is_min = fb.ins().icmp_imm(IntCC::Equal, lhs, i64::from(i32::MIN));
                let is_neg1 = fb.ins().icmp_imm(IntCC::Equal, rhs, -1);
                let is_overflow = fb.ins().band(is_min, is_neg1);
                fb.ins()
                    .brif(is_overflow, overflow_block, &[], normal_block, &[]);

                fb.switch_to_block(overflow_block);
                fb.seal_block(overflow_block);
                let ov_val = fb
                    .ins()
                    .iconst(types::I32, if *is_rem { 0 } else { i64::from(i32::MIN) });
                fb.ins().jump(join_block, &[ov_val.into()]);

                fb.switch_to_block(normal_block);
                fb.seal_block(normal_block);
                let q = if *is_rem {
                    fb.ins().srem(lhs, rhs)
                } else {
                    fb.ins().sdiv(lhs, rhs)
                };
                fb.ins().jump(join_block, &[q.into()]);

                fb.switch_to_block(join_block);
                fb.seal_block(join_block);
                write_reg(&mut fb, *dst, result_val);
            }
            // cite: art interpreter_switch_impl-inl.h#DIV_INT_LIT16, REM_INT_LIT16
            ObjectOp::IntDivRemLit {
                dst,
                src,
                literal,
                is_rem,
                ..
            } => {
                if *literal == 0 {
                    emit_bail_jump(&mut fb, pc);
                    current_terminated = true;
                } else if *literal == -1 {
                    let lhs = read_reg(&mut fb, *src, pc);
                    let value = if *is_rem {
                        fb.ins().iconst(types::I32, 0)
                    } else {
                        fb.ins().ineg(lhs)
                    };
                    write_reg(&mut fb, *dst, value);
                } else {
                    let lhs = read_reg(&mut fb, *src, pc);
                    let rhs = fb.ins().iconst(types::I32, i64::from(*literal));
                    let value = if *is_rem {
                        fb.ins().srem(lhs, rhs)
                    } else {
                        fb.ins().sdiv(lhs, rhs)
                    };
                    write_reg(&mut fb, *dst, value);
                }
            }
            ObjectOp::FloatNeg { dst, src, .. } => {
                let bits = read_float_bits(&mut fb, *src, pc);
                let f = fb.ins().bitcast(types::F32, MemFlags::new(), bits);
                let neg = fb.ins().fneg(f);
                let neg_bits = fb.ins().bitcast(types::I32, MemFlags::new(), neg);
                write_float_bits(&mut fb, *dst, neg_bits);
            }
            ObjectOp::IgetObject {
                dst,
                obj,
                field_index,
                ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let (valid, hdr_ptr) = load_obj_hdr(
                        &mut fb,
                        tags_ptr,
                        words_ptr,
                        heap_ptr,
                        *obj,
                        &mut bb_objects_view,
                        &mut bb_obj_hdr,
                    );
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(valid, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let slot =
                        lookup_field_ic(&mut fb, field_caches_ptr, site, hdr_layout, slow_block);
                    let hdr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, len) as i32,
                    );
                    let slot_ok = fb.ins().icmp(IntCC::UnsignedLessThan, slot, hdr_len);
                    let b_tag = fb.create_block();
                    fb.ins().brif(slot_ok, b_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_tag);
                    fb.seal_block(b_tag);
                    let obj_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, tags) as i32,
                    );
                    let slot_ext = fb.ins().uextend(ptr, slot);
                    let tag_addr = fb.ins().iadd(obj_tags_ptr, slot_ext);
                    let ftag = fb.ins().load(types::I8, MemFlags::trusted(), tag_addr, 0);
                    let is_null = fb.ins().icmp_imm(IntCC::Equal, ftag, REG_TAG_NULL);
                    let ref_shift = fb.ins().iadd_imm(ftag, -REG_TAG_STRING);
                    let is_ref = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, ref_shift, 2);
                    let tag_ok = fb.ins().bor(is_null, is_ref);
                    let b_fast = fb.create_block();
                    fb.ins().brif(tag_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let obj_words_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, words) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(slot_ext, 3);
                    let word_addr = fb.ins().iadd(obj_words_ptr, word_off);
                    let fword = fb.ins().load(types::I64, MemFlags::trusted(), word_addr, 0);
                    fb.ins()
                        .store(MemFlags::trusted(), ftag, tags_ptr, i32::from(*dst));
                    fb.ins()
                        .store(MemFlags::trusted(), fword, words_ptr, i32::from(*dst) * 8);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iget_obj_ref, &[env, d, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iget_obj_ref, &[env, d, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::IgetLong {
                dst,
                obj,
                field_index,
                ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let (valid, hdr_ptr) = load_obj_hdr(
                        &mut fb,
                        tags_ptr,
                        words_ptr,
                        heap_ptr,
                        *obj,
                        &mut bb_objects_view,
                        &mut bb_obj_hdr,
                    );
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(valid, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let slot =
                        lookup_field_ic(&mut fb, field_caches_ptr, site, hdr_layout, slow_block);
                    let hdr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, len) as i32,
                    );
                    let slot_ok = fb.ins().icmp(IntCC::UnsignedLessThan, slot, hdr_len);
                    let b_tag = fb.create_block();
                    fb.ins().brif(slot_ok, b_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_tag);
                    fb.seal_block(b_tag);
                    let obj_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, tags) as i32,
                    );
                    let slot_ext = fb.ins().uextend(ptr, slot);
                    let tag_addr = fb.ins().iadd(obj_tags_ptr, slot_ext);
                    let ftag = fb.ins().load(types::I8, MemFlags::trusted(), tag_addr, 0);
                    let is_long = fb.ins().icmp_imm(IntCC::Equal, ftag, REG_TAG_LONG);
                    let b_fast = fb.create_block();
                    fb.ins().brif(is_long, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let obj_words_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, words) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(slot_ext, 3);
                    let word_addr = fb.ins().iadd(obj_words_ptr, word_off);
                    let fval = fb.ins().load(types::I64, MemFlags::trusted(), word_addr, 0);
                    write_wide(&mut fb, *dst, fval);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iget_long_ref, &[env, d, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    if long_shadow[*dst as usize].is_some() {
                        let rtag = fb.ins().load(
                            types::I8,
                            MemFlags::trusted(),
                            tags_ptr,
                            i32::from(*dst),
                        );
                        let is_long = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_LONG);
                        let b_ok = fb.create_block();
                        let b_bail = fb.create_block();
                        fb.set_cold_block(b_bail);
                        fb.ins().brif(is_long, b_ok, &[], b_bail, &[]);
                        fb.switch_to_block(b_bail);
                        fb.seal_block(b_bail);
                        emit_bail_jump(&mut fb, pc);
                        fb.switch_to_block(b_ok);
                        fb.seal_block(b_ok);
                    }
                    reload_wide(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iget_long_ref, &[env, d, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload_wide(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            ObjectOp::ArrayLength { dst, array, .. } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let has_arr =
                        fb.ins()
                            .icmp_imm(IntCC::NotEqual, kind, i64::from(ARRAY_KIND_NONE));
                    let b_fast = fb.create_block();
                    fb.ins().brif(has_arr, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    write_reg(&mut fb, *dst, arr_len);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(array_length_ref, &[env, d, a, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let a = reg(&mut fb, *array);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(array_length_ref, &[env, d, a, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::ArraySet {
                array, index, src, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let b_kind = fb.create_block();
                    fb.ins().brif(in_bounds, b_kind, &[], slow_block, &[]);

                    fb.switch_to_block(b_kind);
                    fb.seal_block(b_kind);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let src_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*src));
                    let is_int_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_INT));
                    let is_int_val = fb.ins().icmp_imm(IntCC::Equal, src_tag, REG_TAG_INT);
                    let is_flt_val = fb.ins().icmp_imm(IntCC::Equal, src_tag, REG_TAG_FLOAT);
                    let is_word32_val = fb.ins().bor(is_int_val, is_flt_val);
                    let do_int = fb.ins().band(is_int_arr, is_word32_val);
                    let b_store_int = fb.create_block();
                    let b_try_long = fb.create_block();
                    fb.ins().brif(do_int, b_store_int, &[], b_try_long, &[]);

                    fb.switch_to_block(b_store_int);
                    fb.seal_block(b_store_int);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 2);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    let val_i32 = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*src) * 8,
                    );
                    fb.ins().store(MemFlags::trusted(), val_i32, elem_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(b_try_long);
                    fb.seal_block(b_try_long);
                    let is_long_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_LONG));
                    let is_long_val = fb.ins().icmp_imm(IntCC::Equal, src_tag, REG_TAG_LONG);
                    let do_long = fb.ins().band(is_long_arr, is_long_val);
                    let b_store_long = fb.create_block();
                    let b_try_obj = fb.create_block();
                    fb.ins().brif(do_long, b_store_long, &[], b_try_obj, &[]);

                    fb.switch_to_block(b_store_long);
                    fb.seal_block(b_store_long);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 3);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    let val_i64 = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*src) * 8,
                    );
                    fb.ins().store(MemFlags::trusted(), val_i64, elem_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(b_try_obj);
                    fb.seal_block(b_try_obj);
                    let is_obj_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_OBJECT));
                    let shifted_src = fb.ins().iadd_imm(src_tag, -1);
                    let src_unboxed =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedLessThanOrEqual, shifted_src, 6);
                    let try_obj_ok = fb.ins().band(is_obj_arr, src_unboxed);
                    let b_obj_old_tag = fb.create_block();
                    fb.ins()
                        .brif(try_obj_ok, b_obj_old_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_obj_old_tag);
                    fb.seal_block(b_obj_old_tag);
                    let arr_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, tags) as i32,
                    );
                    let idx_ext_obj = fb.ins().uextend(ptr, idx_u32);
                    let etag_addr = fb.ins().iadd(arr_tags_ptr, idx_ext_obj);
                    let old_etag = fb.ins().load(types::I8, MemFlags::trusted(), etag_addr, 0);
                    let old_unboxed =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedLessThanOrEqual, old_etag, REG_TAG_OBJECT);
                    let b_store_obj = fb.create_block();
                    fb.ins()
                        .brif(old_unboxed, b_store_obj, &[], slow_block, &[]);

                    fb.switch_to_block(b_store_obj);
                    fb.seal_block(b_store_obj);
                    let obj_data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(idx_ext_obj, 3);
                    let word_addr = fb.ins().iadd(obj_data_ptr, word_off);
                    let val_word = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*src) * 8,
                    );
                    fb.ins().store(MemFlags::trusted(), src_tag, etag_addr, 0);
                    fb.ins().store(MemFlags::trusted(), val_word, word_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::ArraySetInt {
                array, index, src, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let val_i32 = read_reg(&mut fb, *src, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let is_int_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_INT));
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let fast_ok = fb.ins().band(is_int_arr, in_bounds);
                    let b_store = fb.create_block();
                    fb.ins().brif(fast_ok, b_store, &[], slow_block, &[]);

                    fb.switch_to_block(b_store);
                    fb.seal_block(b_store);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 2);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    fb.ins().store(MemFlags::trusted(), val_i32, elem_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    flush_one(&mut fb, *src);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    flush_one(&mut fb, *src);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::ArraySetLong {
                array, index, src, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let val_i64 = read_wide(&mut fb, *src, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let pre_ok = fb.ins().band(arr_ok, in_arrs);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let is_long_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_LONG));
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let fast_ok = fb.ins().band(is_long_arr, in_bounds);
                    let b_store = fb.create_block();
                    fb.ins().brif(fast_ok, b_store, &[], slow_block, &[]);

                    fb.switch_to_block(b_store);
                    fb.seal_block(b_store);
                    let data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let idx_ext = fb.ins().uextend(ptr, idx_u32);
                    let elem_off = fb.ins().ishl_imm(idx_ext, 3);
                    let elem_addr = fb.ins().iadd(data_ptr, elem_off);
                    fb.ins().store(MemFlags::trusted(), val_i64, elem_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    flush_one(&mut fb, *src);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    flush_one(&mut fb, *src);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::ArraySetObject {
                array, index, src, ..
            } => {
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, _))) = (frame_ptrs, heap_ptrs)
                {
                    let idx_u32 = read_reg(&mut fb, *index, pc);
                    let (arrays_ptr, arrays_len) =
                        load_arrays_view(&mut fb, heap_ptr, &mut bb_arrays_view);
                    let arr_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*array));
                    let arr_id =
                        fb.ins()
                            .load(ptr, MemFlags::trusted(), words_ptr, i32::from(*array) * 8);
                    let arr_slot = fb.ins().band_imm(arr_id, OBJECT_SLOT_MASK as i64);
                    let src_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*src));
                    let arr_ok = fb.ins().icmp_imm(IntCC::Equal, arr_tag, REG_TAG_OBJECT);
                    let in_arrs = fb.ins().icmp(IntCC::UnsignedLessThan, arr_slot, arrays_len);
                    let shifted_src = fb.ins().iadd_imm(src_tag, -1);
                    let src_unboxed =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedLessThanOrEqual, shifted_src, 6);
                    let pre0 = fb.ins().band(arr_ok, in_arrs);
                    let pre_ok = fb.ins().band(pre0, src_unboxed);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(arr_slot, std::mem::size_of::<JitArrayHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(arrays_ptr, hdr_off);
                    let kind = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, kind) as i32,
                    );
                    let arr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, len) as i32,
                    );
                    let is_obj_arr =
                        fb.ins()
                            .icmp_imm(IntCC::Equal, kind, i64::from(ARRAY_KIND_OBJECT));
                    let in_bounds = fb.ins().icmp(IntCC::UnsignedLessThan, idx_u32, arr_len);
                    let hdr_ok = fb.ins().band(is_obj_arr, in_bounds);
                    let b_old_tag = fb.create_block();
                    fb.ins().brif(hdr_ok, b_old_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_old_tag);
                    fb.seal_block(b_old_tag);
                    let arr_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, tags) as i32,
                    );
                    let idx_ext_obj = fb.ins().uextend(ptr, idx_u32);
                    let etag_addr = fb.ins().iadd(arr_tags_ptr, idx_ext_obj);
                    let old_etag = fb.ins().load(types::I8, MemFlags::trusted(), etag_addr, 0);
                    let old_unboxed =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedLessThanOrEqual, old_etag, REG_TAG_OBJECT);
                    let b_store_obj = fb.create_block();
                    fb.ins()
                        .brif(old_unboxed, b_store_obj, &[], slow_block, &[]);

                    fb.switch_to_block(b_store_obj);
                    fb.seal_block(b_store_obj);
                    let obj_data_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitArrayHeader, data) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(idx_ext_obj, 3);
                    let word_addr = fb.ins().iadd(obj_data_ptr, word_off);
                    let val_word = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*src) * 8,
                    );
                    fb.ins().store(MemFlags::trusted(), src_tag, etag_addr, 0);
                    fb.ins().store(MemFlags::trusted(), val_word, word_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *index);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *index);
                    let a = reg(&mut fb, *array);
                    let i = reg(&mut fb, *index);
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(aput_ref, &[env, a, i, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::CheckCast {
                reg: value_reg,
                type_index,
                ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let (objects_ptr, objects_len) =
                        load_objects_view(&mut fb, heap_ptr, &mut bb_objects_view);
                    let tag = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        tags_ptr,
                        i32::from(*value_reg),
                    );
                    let is_null = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_NULL);
                    let b_obj_check = fb.create_block();
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let cont = fb.create_block();
                    fb.ins().brif(is_null, cont, &[], b_obj_check, &[]);

                    fb.switch_to_block(b_obj_check);
                    fb.seal_block(b_obj_check);
                    let is_obj = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_OBJECT);
                    let obj_id = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*value_reg) * 8,
                    );
                    let obj_slot = fb.ins().band_imm(obj_id, OBJECT_SLOT_MASK as i64);
                    let in_objs = fb
                        .ins()
                        .icmp(IntCC::UnsignedLessThan, obj_slot, objects_len);
                    let pre_ok = fb.ins().band(is_obj, in_objs);
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(obj_slot, std::mem::size_of::<JitObjectHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(objects_ptr, hdr_off);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let cache_off =
                        (site as i32) * (std::mem::size_of::<JitFieldCacheSlot>() as i32);
                    let cached_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout) as i32),
                    );
                    let cached_layout2 = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout2) as i32),
                    );
                    let hit0 = fb.ins().icmp(IntCC::Equal, hdr_layout, cached_layout);
                    let hit1 = fb.ins().icmp(IntCC::Equal, hdr_layout, cached_layout2);
                    let layout_ok = fb.ins().bor(hit0, hit1);
                    fb.ins().brif(layout_ok, cont, &[], slow_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let r = reg(&mut fb, *value_reg);
                    let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(check_cast_ref, &[env, r, t, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    fb.ins()
                        .brif(status, exit_block, &[status.into()], cont, &[]);

                    fb.switch_to_block(cont);
                    fb.seal_block(cont);
                } else {
                    let r = reg(&mut fb, *value_reg);
                    let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(check_cast_ref, &[env, r, t, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::CmpLong { dst, a, b, .. } => {
                let lhs = read_wide(&mut fb, *a, pc);
                let rhs = read_wide(&mut fb, *b, pc);
                let gt = fb.ins().icmp(IntCC::SignedGreaterThan, lhs, rhs);
                let lt = fb.ins().icmp(IntCC::SignedLessThan, lhs, rhs);
                let one = fb.ins().iconst(types::I32, 1);
                let zero = fb.ins().iconst(types::I32, 0);
                let minus_one = fb.ins().iconst(types::I32, -1);
                let le = fb.ins().select(lt, minus_one, zero);
                let value = fb.ins().select(gt, one, le);
                write_reg(&mut fb, *dst, value);
            }
            ObjectOp::IputField {
                val,
                obj,
                field_index,
                ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let (valid, hdr_ptr) = load_obj_hdr(
                        &mut fb,
                        tags_ptr,
                        words_ptr,
                        heap_ptr,
                        *obj,
                        &mut bb_objects_view,
                        &mut bb_obj_hdr,
                    );
                    let new_tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*val));
                    let shifted_tag = fb.ins().iadd_imm(new_tag, -1);
                    let val_unboxed =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedLessThanOrEqual, shifted_tag, 6);
                    let pre_ok = fb.ins().band(val_unboxed, valid);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let slot =
                        lookup_field_ic(&mut fb, field_caches_ptr, site, hdr_layout, slow_block);
                    let hdr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, len) as i32,
                    );
                    let slot_ok = fb.ins().icmp(IntCC::UnsignedLessThan, slot, hdr_len);
                    let b_old_tag = fb.create_block();
                    fb.ins().brif(slot_ok, b_old_tag, &[], slow_block, &[]);

                    fb.switch_to_block(b_old_tag);
                    fb.seal_block(b_old_tag);
                    let obj_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, tags) as i32,
                    );
                    let slot_ext = fb.ins().uextend(ptr, slot);
                    let tag_addr = fb.ins().iadd(obj_tags_ptr, slot_ext);
                    let old_tag = fb.ins().load(types::I8, MemFlags::trusted(), tag_addr, 0);
                    let old_unboxed =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedLessThanOrEqual, old_tag, REG_TAG_OBJECT);
                    let b_fast = fb.create_block();
                    fb.ins().brif(old_unboxed, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let obj_words_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, words) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(slot_ext, 3);
                    let word_addr = fb.ins().iadd(obj_words_ptr, word_off);
                    let new_word = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*val) * 8,
                    );
                    fb.ins().store(MemFlags::trusted(), new_tag, tag_addr, 0);
                    fb.ins().store(MemFlags::trusted(), new_word, word_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let v = reg(&mut fb, *val);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iput_ref, &[env, v, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let v = reg(&mut fb, *val);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iput_ref, &[env, v, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::IputInt {
                val,
                obj,
                field_index,
                ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let val_i32 = read_reg(&mut fb, *val, pc);
                    let (valid, hdr_ptr) = load_obj_hdr(
                        &mut fb,
                        tags_ptr,
                        words_ptr,
                        heap_ptr,
                        *obj,
                        &mut bb_objects_view,
                        &mut bb_obj_hdr,
                    );
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_hdr = fb.create_block();
                    fb.ins().brif(valid, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let slot =
                        lookup_field_ic(&mut fb, field_caches_ptr, site, hdr_layout, slow_block);
                    let hdr_len = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, len) as i32,
                    );
                    let slot_ok = fb.ins().icmp(IntCC::UnsignedLessThan, slot, hdr_len);
                    let b_fast = fb.create_block();
                    fb.ins().brif(slot_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let obj_tags_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, tags) as i32,
                    );
                    let slot_ext = fb.ins().uextend(ptr, slot);
                    let tag_addr = fb.ins().iadd(obj_tags_ptr, slot_ext);
                    let obj_words_ptr = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, words) as i32,
                    );
                    let word_off = fb.ins().ishl_imm(slot_ext, 3);
                    let word_addr = fb.ins().iadd(obj_words_ptr, word_off);
                    let int_tag = fb.ins().iconst(types::I8, REG_TAG_INT);
                    let new_word = fb.ins().uextend(types::I64, val_i32);
                    fb.ins().store(MemFlags::trusted(), int_tag, tag_addr, 0);
                    fb.ins().store(MemFlags::trusted(), new_word, word_addr, 0);
                    let one = fb.ins().iconst(types::I8, 1);
                    fb.ins().store(MemFlags::trusted(), one, env, 0);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    flush_one(&mut fb, *val);
                    let v = reg(&mut fb, *val);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iput_ref, &[env, v, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    flush_one(&mut fb, *val);
                    let v = reg(&mut fb, *val);
                    let o = reg(&mut fb, *obj);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(iput_ref, &[env, v, o, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
            }
            ObjectOp::SgetInt {
                dst, field_index, ..
            }
            | ObjectOp::SgetFloat {
                dst, field_index, ..
            } => {
                let is_float = matches!(op, ObjectOp::SgetFloat { .. });
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((_, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let cache_off =
                        (site as i32) * (std::mem::size_of::<JitFieldCacheSlot>() as i32);
                    let cached_tag = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout) as i32),
                    );
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_fast = fb.create_block();
                    let tag_ok = if is_float {
                        fb.ins().icmp_imm(IntCC::Equal, cached_tag, REG_TAG_FLOAT)
                    } else if shadow[*dst as usize].is_some() {
                        fb.ins().icmp_imm(IntCC::Equal, cached_tag, REG_TAG_INT)
                    } else {
                        let is_int = fb.ins().icmp_imm(IntCC::Equal, cached_tag, REG_TAG_INT);
                        let is_flt = fb.ins().icmp_imm(IntCC::Equal, cached_tag, REG_TAG_FLOAT);
                        fb.ins().bor(is_int, is_flt)
                    };
                    fb.ins().brif(tag_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let cached_val = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot) as i32),
                    );
                    if shadow[*dst as usize].is_some() {
                        write_reg(&mut fb, *dst, cached_val);
                    } else {
                        let tag_i8 = fb.ins().ireduce(types::I8, cached_tag);
                        let wide = fb.ins().uextend(types::I64, cached_val);
                        fb.ins()
                            .store(MemFlags::trusted(), tag_i8, tags_ptr, i32::from(*dst));
                        fb.ins()
                            .store(MemFlags::trusted(), wide, words_ptr, i32::from(*dst) * 8);
                    }
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(sget_int_ref, &[env, d, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    if shadow[*dst as usize].is_some() {
                        let rtag = fb.ins().load(
                            types::I8,
                            MemFlags::trusted(),
                            tags_ptr,
                            i32::from(*dst),
                        );
                        let is_int = fb.ins().icmp_imm(IntCC::Equal, rtag, REG_TAG_INT);
                        let b_ok = fb.create_block();
                        let b_bail = fb.create_block();
                        fb.set_cold_block(b_bail);
                        fb.ins().brif(is_int, b_ok, &[], b_bail, &[]);
                        fb.switch_to_block(b_bail);
                        fb.seal_block(b_bail);
                        emit_bail_jump(&mut fb, pc);
                        fb.switch_to_block(b_ok);
                        fb.seal_block(b_ok);
                    }
                    reload(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(sget_int_ref, &[env, d, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                }
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            ObjectOp::SgetObject {
                dst, field_index, ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((_, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let cache_off =
                        (site as i32) * (std::mem::size_of::<JitFieldCacheSlot>() as i32);
                    let cached_tag = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout) as i32),
                    );
                    let is_null = fb.ins().icmp_imm(IntCC::Equal, cached_tag, REG_TAG_NULL);
                    let ref_shift = fb.ins().iadd_imm(cached_tag, -REG_TAG_STRING);
                    let is_ref = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, ref_shift, 2);
                    let tag_ok = fb.ins().bor(is_null, is_ref);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_fast = fb.create_block();
                    fb.ins().brif(tag_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let cached_low = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot) as i32),
                    );
                    let cached_high = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot2) as i32),
                    );
                    let tag_i8 = fb.ins().ireduce(types::I8, cached_tag);
                    let low = fb.ins().uextend(types::I64, cached_low);
                    let high = fb.ins().uextend(types::I64, cached_high);
                    let high = fb.ins().ishl_imm(high, 32);
                    let wide = fb.ins().bor(low, high);
                    fb.ins()
                        .store(MemFlags::trusted(), tag_i8, tags_ptr, i32::from(*dst));
                    fb.ins()
                        .store(MemFlags::trusted(), wide, words_ptr, i32::from(*dst) * 8);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(sget_obj_ref, &[env, d, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(sget_obj_ref, &[env, d, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            // cite: art nterp.cc#NterpGetStaticField
            ObjectOp::SgetLong {
                dst, field_index, ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some(_), Some((_, field_caches_ptr))) = (frame_ptrs, heap_ptrs) {
                    let cache_off =
                        (site as i32) * (std::mem::size_of::<JitFieldCacheSlot>() as i32);
                    let cached_tag = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, layout) as i32),
                    );
                    let tag_ok = fb.ins().icmp_imm(IntCC::Equal, cached_tag, REG_TAG_LONG);
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    let b_fast = fb.create_block();
                    fb.ins().brif(tag_ok, b_fast, &[], slow_block, &[]);

                    fb.switch_to_block(b_fast);
                    fb.seal_block(b_fast);
                    let lo32 = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot) as i32),
                    );
                    let hi32 = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        field_caches_ptr,
                        cache_off + (std::mem::offset_of!(JitFieldCacheSlot, slot2) as i32),
                    );
                    let lo64 = fb.ins().uextend(types::I64, lo32);
                    let hi64 = fb.ins().uextend(types::I64, hi32);
                    let hi_shifted = fb.ins().ishl_imm(hi64, 32);
                    let wide = fb.ins().bor(lo64, hi_shifted);
                    write_wide(&mut fb, *dst, wide);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(sget_long_ref, &[env, d, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload_wide(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb.ins().call(sget_long_ref, &[env, d, f, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload_wide(&mut fb, *dst);
                }
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            // cite: art interpreter_switch_impl-inl.h#SPUT
            ObjectOp::SputField {
                val, field_index, ..
            } => {
                guard_direct_slow(&mut fb);
                flush_one(&mut fb, *val);
                let v = reg(&mut fb, *val);
                let f = fb.ins().iconst(types::I32, i64::from(*field_index));
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(sput_field_ref, &[env, v, f, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            // cite: art interpreter_switch_impl-inl.h#FILLED_NEW_ARRAY, FILLED_NEW_ARRAY_RANGE
            ObjectOp::FilledNewArray { args, .. } => {
                guard_direct_slow(&mut fb);
                for &arg_reg in args {
                    flush_one(&mut fb, arg_reg);
                }
                let packed_result = match ops.get(index + 1) {
                    Some(ObjectOp::MoveResult { dst, wide, .. }) if !is_leader[index + 1] => {
                        skip_next = true;
                        (1u32 << 16) | (u32::from(*dst) << 1) | u32::from(*wide)
                    }
                    Some(ObjectOp::MoveResult { .. }) => 2u32 << 16,
                    _ => 0,
                };
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let res_v = fb.ins().iconst(types::I32, i64::from(packed_result));
                let call = fb.ins().call(filled_new_array_ref, &[env, pcv, res_v]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            // cite: art interpreter_switch_impl-inl.h#FILL_ARRAY_DATA
            ObjectOp::FillArrayData { array, .. } => {
                guard_direct_slow(&mut fb);
                let a = reg(&mut fb, *array);
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(fill_array_data_ref, &[env, a, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            ObjectOp::NewInstance {
                dst, type_index, ..
            } => {
                let d = reg(&mut fb, *dst);
                let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(new_instance_ref, &[env, d, t, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            ObjectOp::NewArray {
                dst,
                size,
                type_index,
                ..
            } => {
                flush_one(&mut fb, *size);
                let d = reg(&mut fb, *dst);
                let s = reg(&mut fb, *size);
                let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(new_array_ref, &[env, d, s, t, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            ObjectOp::ConstString {
                dst, string_index, ..
            } => {
                let d = reg(&mut fb, *dst);
                let sidx = fb.ins().iconst(types::I32, i64::from(*string_index));
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(const_string_ref, &[env, d, sidx, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
            }
            ObjectOp::ConstClass {
                dst, type_index, ..
            } => {
                let d = reg(&mut fb, *dst);
                let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(const_class_ref, &[env, d, t, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
            }
            ObjectOp::InstanceOf {
                dst,
                reg: value_reg,
                type_index,
                ..
            } => {
                let site = field_site_idx;
                field_site_idx += 1;
                if let (Some((tags_ptr, words_ptr)), Some((heap_ptr, field_caches_ptr))) =
                    (frame_ptrs, heap_ptrs)
                {
                    let (objects_ptr, objects_len) =
                        load_objects_view(&mut fb, heap_ptr, &mut bb_objects_view);
                    let tag = fb.ins().load(
                        types::I8,
                        MemFlags::trusted(),
                        tags_ptr,
                        i32::from(*value_reg),
                    );
                    let is_null = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_NULL);
                    let b_null = fb.create_block();
                    let b_obj_check = fb.create_block();
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let done_block = fb.create_block();
                    fb.ins().brif(is_null, b_null, &[], b_obj_check, &[]);

                    fb.switch_to_block(b_null);
                    fb.seal_block(b_null);
                    let zero = fb.ins().iconst(types::I32, 0);
                    write_reg(&mut fb, *dst, zero);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(b_obj_check);
                    fb.seal_block(b_obj_check);
                    let is_obj = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_OBJECT);
                    let obj_id = fb.ins().load(
                        ptr,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*value_reg) * 8,
                    );
                    let obj_slot = fb.ins().band_imm(obj_id, OBJECT_SLOT_MASK as i64);
                    let in_objs = fb
                        .ins()
                        .icmp(IntCC::UnsignedLessThan, obj_slot, objects_len);
                    let pre_ok = fb.ins().band(is_obj, in_objs);
                    let b_hdr = fb.create_block();
                    fb.ins().brif(pre_ok, b_hdr, &[], slow_block, &[]);

                    fb.switch_to_block(b_hdr);
                    fb.seal_block(b_hdr);
                    let hdr_off = fb
                        .ins()
                        .imul_imm(obj_slot, std::mem::size_of::<JitObjectHeader>() as i64);
                    let hdr_ptr = fb.ins().iadd(objects_ptr, hdr_off);
                    let hdr_layout = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        hdr_ptr,
                        std::mem::offset_of!(JitObjectHeader, layout) as i32,
                    );
                    let cached_res =
                        lookup_field_ic(&mut fb, field_caches_ptr, site, hdr_layout, slow_block);
                    write_reg(&mut fb, *dst, cached_res);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let r = reg(&mut fb, *value_reg);
                    let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb
                        .ins()
                        .call(helpers.instance_of_ref, &[env, d, r, t, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                    fb.ins().jump(done_block, &[]);

                    fb.switch_to_block(done_block);
                    fb.seal_block(done_block);
                } else {
                    let d = reg(&mut fb, *dst);
                    let r = reg(&mut fb, *value_reg);
                    let t = fb.ins().iconst(types::I32, i64::from(*type_index));
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let sv = fb.ins().iconst(types::I32, i64::from(site));
                    let call = fb
                        .ins()
                        .call(helpers.instance_of_ref, &[env, d, r, t, pcv, sv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    reload(&mut fb, *dst);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::Move { dst, src } => {
                if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                    let tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*src));
                    let shifted = fb.ins().iadd_imm(tag, -1);
                    let is_unboxed = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, shifted, 6);
                    let fast_block = fb.create_block();
                    let slow_block = fb.create_block();
                    fb.set_cold_block(slow_block);
                    let cont = fb.create_block();
                    fb.ins().brif(is_unboxed, fast_block, &[], slow_block, &[]);

                    fb.switch_to_block(fast_block);
                    fb.seal_block(fast_block);
                    fb.ins()
                        .store(MemFlags::trusted(), tag, tags_ptr, i32::from(*dst));
                    let word = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*src) * 8,
                    );
                    fb.ins()
                        .store(MemFlags::trusted(), word, words_ptr, i32::from(*dst) * 8);
                    fb.ins().jump(cont, &[]);

                    fb.switch_to_block(slow_block);
                    fb.seal_block(slow_block);
                    guard_direct_slow(&mut fb);
                    let d = reg(&mut fb, *dst);
                    let s_ = reg(&mut fb, *src);
                    fb.ins().call(move_ref, &[env, d, s_]);
                    fb.ins().jump(cont, &[]);

                    fb.switch_to_block(cont);
                    fb.seal_block(cont);
                } else {
                    let d = reg(&mut fb, *dst);
                    let s_ = reg(&mut fb, *src);
                    fb.ins().call(move_ref, &[env, d, s_]);
                }
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::Invoke { .. } => {
                let mut result_info: Option<(u16, bool)> = None;
                let mut result_is_int = false;
                let mut unfused_move_result = false;
                let (site, packed_result) = if direct_frame {
                    let idx = *invoke_index_by_pc.get(&pc)?;
                    let packed = match ops.get(index + 1) {
                        Some(ObjectOp::MoveResult { dst, wide, .. }) if !is_leader[index + 1] => {
                            skip_next = true;
                            result_info = Some((*dst, *wide));
                            (1u32 << 16) | (u32::from(*dst) << 1) | u32::from(*wide)
                        }
                        Some(ObjectOp::MoveResultInt { dst, .. }) if !is_leader[index + 1] => {
                            skip_next = true;
                            result_info = Some((*dst, false));
                            result_is_int = true;
                            (1u32 << 16) | (u32::from(*dst) << 1)
                        }
                        Some(ObjectOp::MoveResult { .. } | ObjectOp::MoveResultInt { .. }) => {
                            unfused_move_result = true;
                            2u32 << 16
                        }
                        _ => 0,
                    };
                    (idx, packed)
                } else {
                    (pc, 0)
                };
                let flush_invoke_args = |fb: &mut FunctionBuilder| {
                    if direct_frame {
                        if let Some(invoke) = invokes.get(site as usize) {
                            let mut prev_wide_hi: Option<u16> = None;
                            for &arg_reg in &invoke.argument_registers {
                                if prev_wide_hi == Some(arg_reg) {
                                    prev_wide_hi = None;
                                    continue;
                                }
                                if long_shadow
                                    .get(arg_reg as usize)
                                    .copied()
                                    .flatten()
                                    .is_some()
                                {
                                    flush_one(fb, arg_reg);
                                    prev_wide_hi = Some(arg_reg.saturating_add(1));
                                } else {
                                    if shadow.get(arg_reg as usize).copied().flatten().is_some() {
                                        flush_one(fb, arg_reg);
                                    }
                                    prev_wide_hi = None;
                                }
                            }
                            return;
                        }
                    }
                    flush_all(fb);
                };
                let can_direct_call = direct_frame
                    && invokes
                        .get(site as usize)
                        .is_some_and(|inv| inv.can_direct_call);
                if let (
                    Some((tags_ptr, words_ptr)),
                    Some((heap_ptr, _)),
                    Some(ic_base),
                    Some(direct_invoke_ref),
                    false,
                    true,
                ) = (
                    frame_ptrs,
                    heap_ptrs,
                    invoke_caches_ptr,
                    helpers.direct_invoke_ref,
                    unfused_move_result,
                    can_direct_call,
                ) {
                    flush_invoke_args(&mut fb);
                    let slot_off =
                        (site as i64) * (std::mem::size_of::<JitInvokeCacheSlot>() as i64);
                    let slot_ptr = fb.ins().iadd_imm(ic_base, slot_off);
                    let site_and_packed = fb.ins().iconst(
                        types::I64,
                        (i64::from(site) << 32) | i64::from(packed_result),
                    );
                    let call = fb.ins().call(
                        direct_invoke_ref,
                        &[
                            env,
                            tags_ptr,
                            words_ptr,
                            heap_ptr,
                            slot_ptr,
                            site_and_packed,
                        ],
                    );
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                } else {
                    guard_direct_slow(&mut fb);
                    flush_invoke_args(&mut fb);
                    let site_v = fb.ins().iconst(types::I32, i64::from(site));
                    let res_v = fb.ins().iconst(types::I32, i64::from(packed_result));
                    let call = fb.ins().call(invoke_ref, &[env, site_v, res_v]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                }
                if result_is_int {
                    if let Some((dst, false)) = result_info {
                        reload(&mut fb, dst);
                    }
                }
                bb_objects_view = None;
                bb_arrays_view = None;
                bb_obj_hdr.clear();
            }
            ObjectOp::MoveResult { dst, wide, .. } => {
                guard_direct_slow(&mut fb);
                let d = reg(&mut fb, *dst);
                let w = fb.ins().iconst(types::I32, i64::from(*wide));
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(move_result_ref, &[env, d, w, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                bb_obj_hdr.remove(dst);
                if *wide {
                    bb_obj_hdr.remove(&dst.saturating_add(1));
                }
            }
            ObjectOp::MoveResultInt { dst, .. } => {
                guard_direct_slow(&mut fb);
                let d = reg(&mut fb, *dst);
                let w = fb.ins().iconst(types::I32, 0);
                let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                let call = fb.ins().call(move_result_ref, &[env, d, w, pcv]);
                let status = fb.inst_results(call)[0];
                check_status(&mut fb, status, exit_block);
                reload(&mut fb, *dst);
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::Goto { target } => {
                fb.ins().jump(op_block[target], &[]);
                current_terminated = true;
            }
            ObjectOp::IfCmp {
                a, b, cmp, target, ..
            } => {
                let fallthrough = *op_block.get(&(index + 1))?;
                let target_block = op_block[target];
                if let (Some((tags_ptr, words_ptr)), true) = (
                    frame_ptrs,
                    shadow[*a as usize].is_none()
                        && shadow[*b as usize].is_none()
                        && matches!(cmp, JitCmp::Eq | JitCmp::Ne),
                ) {
                    let (eq_block, ne_block) = match cmp {
                        JitCmp::Eq => (target_block, fallthrough),
                        _ => (fallthrough, target_block),
                    };
                    let tag_a =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*a));
                    let tag_b =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*b));
                    let a_int = fb.ins().icmp_imm(IntCC::Equal, tag_a, REG_TAG_INT);
                    let b_int = fb.ins().icmp_imm(IntCC::Equal, tag_b, REG_TAG_INT);
                    let both_int = fb.ins().band(a_int, b_int);
                    let int_block = fb.create_block();
                    let ref_check = fb.create_block();
                    fb.ins().brif(both_int, int_block, &[], ref_check, &[]);

                    fb.switch_to_block(int_block);
                    fb.seal_block(int_block);
                    let lhs = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*a) * 8,
                    );
                    let rhs = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*b) * 8,
                    );
                    let cond = fb.ins().icmp(IntCC::Equal, lhs, rhs);
                    fb.ins().brif(cond, eq_block, &[], ne_block, &[]);

                    fb.switch_to_block(ref_check);
                    fb.seal_block(ref_check);
                    let a_shift = fb.ins().iadd_imm(tag_a, -REG_TAG_STRING);
                    let a_in_5_7 = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, a_shift, 2);
                    let same_tag = fb.ins().icmp(IntCC::Equal, tag_a, tag_b);
                    let both_same_ref = fb.ins().band(a_in_5_7, same_tag);
                    let obj_block = fb.create_block();
                    let null_check = fb.create_block();
                    fb.ins()
                        .brif(both_same_ref, obj_block, &[], null_check, &[]);

                    fb.switch_to_block(obj_block);
                    fb.seal_block(obj_block);
                    let lhs_id = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*a) * 8,
                    );
                    let rhs_id = fb.ins().load(
                        types::I64,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*b) * 8,
                    );
                    let same_obj = fb.ins().icmp(IntCC::Equal, lhs_id, rhs_id);
                    fb.ins().brif(same_obj, eq_block, &[], ne_block, &[]);

                    fb.switch_to_block(null_check);
                    fb.seal_block(null_check);
                    let a_null = fb.ins().icmp_imm(IntCC::Equal, tag_a, REG_TAG_NULL);
                    let b_null = fb.ins().icmp_imm(IntCC::Equal, tag_b, REG_TAG_NULL);
                    let both_null = fb.ins().band(a_null, b_null);
                    let one_null_check = fb.create_block();
                    fb.ins().brif(both_null, eq_block, &[], one_null_check, &[]);

                    fb.switch_to_block(one_null_check);
                    fb.seal_block(one_null_check);
                    let a_ref =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, tag_a, REG_TAG_STRING);
                    let b_ref =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, tag_b, REG_TAG_STRING);
                    let a_null_b_ref = fb.ins().band(a_null, b_ref);
                    let b_null_a_ref = fb.ins().band(b_null, a_ref);
                    let null_vs_ref = fb.ins().bor(a_null_b_ref, b_null_a_ref);
                    let b_shift = fb.ins().iadd_imm(tag_b, -REG_TAG_STRING);
                    let b_in_5_7 = fb
                        .ins()
                        .icmp_imm(IntCC::UnsignedLessThanOrEqual, b_shift, 2);
                    let diff_unboxed_ref = fb.ins().band(a_in_5_7, b_in_5_7);
                    let definitely_ne = fb.ins().bor(null_vs_ref, diff_unboxed_ref);
                    let slow_eq_block = fb.create_block();
                    fb.set_cold_block(slow_eq_block);
                    fb.ins()
                        .brif(definitely_ne, ne_block, &[], slow_eq_block, &[]);

                    fb.switch_to_block(slow_eq_block);
                    fb.seal_block(slow_eq_block);
                    guard_direct_slow(&mut fb);
                    let ra = reg(&mut fb, *a);
                    let rb = reg(&mut fb, *b);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(values_eq_ref, &[env, ra, rb, pcv]);
                    let eq_res = fb.inst_results(call)[0];
                    let is_err = fb.ins().icmp_imm(IntCC::SignedLessThan, eq_res, 0);
                    let bail_block = fb.create_block();
                    fb.set_cold_block(bail_block);
                    let branch_res = fb.create_block();
                    fb.ins().brif(is_err, bail_block, &[], branch_res, &[]);

                    fb.switch_to_block(branch_res);
                    fb.seal_block(branch_res);
                    fb.ins().brif(eq_res, eq_block, &[], ne_block, &[]);

                    fb.switch_to_block(bail_block);
                    fb.seal_block(bail_block);
                    emit_bail_jump(&mut fb, pc);
                } else {
                    let lhs = read_reg(&mut fb, *a, pc);
                    let rhs = read_reg(&mut fb, *b, pc);
                    let cond = fb.ins().icmp(int_cc(*cmp), lhs, rhs);
                    fb.ins().brif(cond, target_block, &[], fallthrough, &[]);
                }
                current_terminated = true;
            }
            ObjectOp::IfZero { a, cmp, target, .. } => {
                let fallthrough = *op_block.get(&(index + 1))?;
                let target_block = op_block[target];
                if let (Some((tags_ptr, words_ptr)), true) = (
                    frame_ptrs,
                    shadow[*a as usize].is_none() && matches!(cmp, JitCmp::Eq | JitCmp::Ne),
                ) {
                    let (zero_block, nonzero_block) = match cmp {
                        JitCmp::Eq => (target_block, fallthrough),
                        _ => (fallthrough, target_block),
                    };
                    let tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*a));
                    let is_int = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_INT);
                    let int_block = fb.create_block();
                    let non_int = fb.create_block();
                    fb.ins().brif(is_int, int_block, &[], non_int, &[]);

                    fb.switch_to_block(int_block);
                    fb.seal_block(int_block);
                    let lhs = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*a) * 8,
                    );
                    let is_zero = fb.ins().icmp_imm(IntCC::Equal, lhs, 0);
                    fb.ins().brif(is_zero, zero_block, &[], nonzero_block, &[]);

                    fb.switch_to_block(non_int);
                    fb.seal_block(non_int);
                    let is_null = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_NULL);
                    let ref_check = fb.create_block();
                    fb.ins().brif(is_null, zero_block, &[], ref_check, &[]);

                    fb.switch_to_block(ref_check);
                    fb.seal_block(ref_check);
                    let is_ref =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, tag, REG_TAG_STRING);
                    let bail_block = fb.create_block();
                    fb.set_cold_block(bail_block);
                    fb.ins().brif(is_ref, nonzero_block, &[], bail_block, &[]);

                    fb.switch_to_block(bail_block);
                    fb.seal_block(bail_block);
                    emit_bail_jump(&mut fb, pc);
                } else {
                    let lhs = read_reg(&mut fb, *a, pc);
                    let zero = fb.ins().iconst(types::I32, 0);
                    let cond = fb.ins().icmp(int_cc(*cmp), lhs, zero);
                    fb.ins().brif(cond, target_block, &[], fallthrough, &[]);
                }
                current_terminated = true;
            }
            ObjectOp::IfCmpInt {
                a, b, cmp, target, ..
            } => {
                let fallthrough = *op_block.get(&(index + 1))?;
                let target_block = op_block[target];
                let lhs = read_reg(&mut fb, *a, pc);
                let rhs = read_reg(&mut fb, *b, pc);
                let cond = fb.ins().icmp(int_cc(*cmp), lhs, rhs);
                fb.ins().brif(cond, target_block, &[], fallthrough, &[]);
                current_terminated = true;
            }
            ObjectOp::IfZeroInt { a, cmp, target, .. } => {
                let fallthrough = *op_block.get(&(index + 1))?;
                let target_block = op_block[target];
                let lhs = read_reg(&mut fb, *a, pc);
                let zero = fb.ins().iconst(types::I32, 0);
                let cond = fb.ins().icmp(int_cc(*cmp), lhs, zero);
                fb.ins().brif(cond, target_block, &[], fallthrough, &[]);
                current_terminated = true;
            }
            ObjectOp::IfZeroRef { a, eq, target, .. } => {
                let fallthrough = *op_block.get(&(index + 1))?;
                let target_block = op_block[target];
                if let Some((tags_ptr, words_ptr)) = frame_ptrs {
                    let (zero_block, nonzero_block) = if *eq {
                        (target_block, fallthrough)
                    } else {
                        (fallthrough, target_block)
                    };
                    let tag =
                        fb.ins()
                            .load(types::I8, MemFlags::trusted(), tags_ptr, i32::from(*a));
                    let is_ref =
                        fb.ins()
                            .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, tag, REG_TAG_STRING);
                    let null_check = fb.create_block();
                    fb.ins().brif(is_ref, nonzero_block, &[], null_check, &[]);

                    fb.switch_to_block(null_check);
                    fb.seal_block(null_check);
                    let is_null = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_NULL);
                    let int_check = fb.create_block();
                    fb.set_cold_block(int_check);
                    fb.ins().brif(is_null, zero_block, &[], int_check, &[]);

                    fb.switch_to_block(int_check);
                    fb.seal_block(int_check);
                    let is_int = fb.ins().icmp_imm(IntCC::Equal, tag, REG_TAG_INT);
                    let int_zero_block = fb.create_block();
                    let bail_block = fb.create_block();
                    fb.set_cold_block(int_zero_block);
                    fb.set_cold_block(bail_block);
                    fb.ins().brif(is_int, int_zero_block, &[], bail_block, &[]);

                    fb.switch_to_block(int_zero_block);
                    fb.seal_block(int_zero_block);
                    let lhs = fb.ins().load(
                        types::I32,
                        MemFlags::trusted(),
                        words_ptr,
                        i32::from(*a) * 8,
                    );
                    let is_zero = fb.ins().icmp_imm(IntCC::Equal, lhs, 0);
                    fb.ins().brif(is_zero, zero_block, &[], nonzero_block, &[]);

                    fb.switch_to_block(bail_block);
                    fb.seal_block(bail_block);
                    emit_bail_jump(&mut fb, pc);
                } else {
                    emit_bail_jump(&mut fb, pc);
                }
                current_terminated = true;
            }
            ObjectOp::Switch {
                reg: value_reg,
                cases,
                default_target,
                ..
            } => {
                let val = read_reg(&mut fb, *value_reg, pc);
                let mut switch = cranelift_frontend::Switch::new();
                let mut seen_keys = std::collections::HashSet::with_capacity(cases.len());
                for &(key, target) in cases {
                    if seen_keys.insert(key) {
                        switch.set_entry(u128::from(key as u32), op_block[&target]);
                    }
                }
                switch.emit(&mut fb, val, op_block[default_target]);
                current_terminated = true;
            }
            ObjectOp::Bail { .. } => {
                emit_bail_jump(&mut fb, pc);
                current_terminated = true;
            }
            ObjectOp::Return { src, .. } => {
                flush_one(&mut fb, *src);
                if direct_frame {
                    let code = fb.ins().iconst(
                        types::I32,
                        (i64::from(JIT_STATUS_RETURN_PRIM_TAG) << 16) | i64::from(*src),
                    );
                    fb.ins().return_(&[code]);
                } else {
                    let s = reg(&mut fb, *src);
                    let pcv = fb.ins().iconst(types::I32, i64::from(pc));
                    let call = fb.ins().call(return_int_ref, &[env, s, pcv]);
                    let status = fb.inst_results(call)[0];
                    check_status(&mut fb, status, exit_block);
                    let zero = fb.ins().iconst(types::I32, 0);
                    fb.ins().return_(&[zero]);
                }
                current_terminated = true;
            }
            ObjectOp::ReturnVoid => {
                if direct_frame {
                    let code = fb
                        .ins()
                        .iconst(types::I32, i64::from(JIT_STATUS_RETURN_VOID));
                    fb.ins().return_(&[code]);
                } else {
                    fb.ins().call(return_void_ref, &[env]);
                    let zero = fb.ins().iconst(types::I32, 0);
                    fb.ins().return_(&[zero]);
                }
                current_terminated = true;
            }
            ObjectOp::ReturnObject { src } => {
                if direct_frame {
                    let code = fb.ins().iconst(
                        types::I32,
                        (i64::from(JIT_STATUS_RETURN_OBJ_TAG) << 16) | i64::from(*src),
                    );
                    fb.ins().return_(&[code]);
                } else {
                    let s = reg(&mut fb, *src);
                    fb.ins().call(return_object_ref, &[env, s]);
                    let zero = fb.ins().iconst(types::I32, 0);
                    fb.ins().return_(&[zero]);
                }
                current_terminated = true;
            }
        }
        match op {
            ObjectOp::Const { dst, .. }
            | ObjectOp::BinOp { dst, .. }
            | ObjectOp::BinOpLit { dst, .. }
            | ObjectOp::UnOp { dst, .. }
            | ObjectOp::IntDivRem { dst, .. }
            | ObjectOp::IntDivRemLit { dst, .. }
            | ObjectOp::LongToInt { dst, .. }
            | ObjectOp::FloatBits { dst, .. }
            | ObjectOp::BitsToFloat { dst, .. }
            | ObjectOp::FloatBinOp { dst, .. }
            | ObjectOp::FloatNeg { dst, .. }
            | ObjectOp::CmpFloat { dst, .. }
            | ObjectOp::CmpDouble { dst, .. }
            | ObjectOp::CmpLong { dst, .. } => {
                bb_obj_hdr.remove(dst);
            }
            ObjectOp::Convert { dst, kind, .. } => {
                bb_obj_hdr.remove(dst);
                if matches!(
                    kind,
                    JitConvKind::IntToDouble
                        | JitConvKind::LongToDouble
                        | JitConvKind::FloatToLong
                        | JitConvKind::FloatToDouble
                        | JitConvKind::DoubleToLong
                ) {
                    bb_obj_hdr.remove(&dst.saturating_add(1));
                }
            }
            ObjectOp::LongConst { dst, .. }
            | ObjectOp::LongDivRem { dst, .. }
            | ObjectOp::DoubleBinOp { dst, .. }
            | ObjectOp::DoubleNeg { dst, .. }
            | ObjectOp::IntToLong { dst, .. }
            | ObjectOp::MoveWide { dst, .. } => {
                bb_obj_hdr.remove(dst);
                bb_obj_hdr.remove(&dst.saturating_add(1));
            }
            _ => {}
        }
    }

    if !current_terminated {
        return None;
    }

    fb.switch_to_block(shared_bail_block);
    let call = fb.ins().call(bail_ref, &[env, shared_bail_pc]);
    let bail_status = fb.inst_results(call)[0];
    fb.ins().jump(exit_block, &[bail_status.into()]);
    fb.seal_block(shared_bail_block);
    fb.switch_to_block(exit_block);
    flush_all(&mut fb);
    if let (true, Some(direct_finish_ref)) = (direct_frame, helpers.direct_finish_ref) {
        let is_direct = fb.ins().load(types::I8, MemFlags::trusted(), env, 1);
        let b_dir = fb.create_block();
        let b_root = fb.create_block();
        fb.set_cold_block(b_dir);
        fb.ins().brif(is_direct, b_dir, &[], b_root, &[]);
        fb.switch_to_block(b_dir);
        fb.seal_block(b_dir);
        let call = fb.ins().call(direct_finish_ref, &[env, exit_status]);
        let dir_status = fb.inst_results(call)[0];
        fb.ins().return_(&[dir_status]);
        fb.switch_to_block(b_root);
        fb.seal_block(b_root);
    }
    fb.ins().return_(&[exit_status]);
    fb.seal_block(exit_block);
    if let Some(pbail) = prologue_bail_block {
        fb.switch_to_block(pbail);
        let zero_pc = fb.ins().iconst(types::I32, 0);
        let call = fb.ins().call(bail_ref, &[env, zero_pc]);
        let status = fb.inst_results(call)[0];
        if let (true, Some(direct_finish_ref)) = (direct_frame, helpers.direct_finish_ref) {
            let is_direct = fb.ins().load(types::I8, MemFlags::trusted(), env, 1);
            let b_dir = fb.create_block();
            let b_root = fb.create_block();
            fb.set_cold_block(b_dir);
            fb.ins().brif(is_direct, b_dir, &[], b_root, &[]);
            fb.switch_to_block(b_dir);
            fb.seal_block(b_dir);
            let dcall = fb.ins().call(direct_finish_ref, &[env, status]);
            let dstatus = fb.inst_results(dcall)[0];
            fb.ins().return_(&[dstatus]);
            fb.switch_to_block(b_root);
            fb.seal_block(b_root);
        }
        fb.ins().return_(&[status]);
        fb.seal_block(pbail);
    }
    for block in op_block.values() {
        fb.seal_block(*block);
    }
    fb.finalize();

    Some((min_register_count, field_site_idx as usize, direct_safe))
}

// cite: art dex_instruction_list.h#INVOKE_VIRTUAL, INVOKE_SUPER, INVOKE_DIRECT, INVOKE_STATIC, INVOKE_INTERFACE
#[derive(Debug, Clone)]
pub struct CompiledInvoke {
    pub pc: u32,
    pub kind: crate::dex_interpreter::DexInvokeKind,
    pub range: bool,
    pub method_index: u32,
    pub argument_registers: crate::dex_interpreter::DexInvocationRegisters,
    pub declaring_class_descriptor: Option<std::rc::Rc<str>>,
    pub can_direct_call: bool,
}

// cite: art dex_instruction_list.h#INVOKE_VIRTUAL, INVOKE_VIRTUAL_RANGE
fn decode_invoke_metadata(instructions: &[u16], pc: usize) -> Option<CompiledInvoke> {
    let insn = *instructions.get(pc)?;
    let opcode = (insn & 0x00ff) as u8;
    let method_index = u32::from(*instructions.get(pc + 1)?);
    let arg_word = *instructions.get(pc + 2)?;
    let (kind, range) = match opcode {
        0x6e => (crate::dex_interpreter::DexInvokeKind::Virtual, false),
        0x6f => (crate::dex_interpreter::DexInvokeKind::Super, false),
        0x70 => (crate::dex_interpreter::DexInvokeKind::Direct, false),
        0x71 => (crate::dex_interpreter::DexInvokeKind::Static, false),
        0x72 => (crate::dex_interpreter::DexInvokeKind::Interface, false),
        0x74 => (crate::dex_interpreter::DexInvokeKind::Virtual, true),
        0x75 => (crate::dex_interpreter::DexInvokeKind::Super, true),
        0x76 => (crate::dex_interpreter::DexInvokeKind::Direct, true),
        0x77 => (crate::dex_interpreter::DexInvokeKind::Static, true),
        0x78 => (crate::dex_interpreter::DexInvokeKind::Interface, true),
        _ => return None,
    };
    let mut argument_registers = crate::dex_interpreter::DexInvocationRegisters::new();
    if range {
        let count = (insn >> 8) & 0x00ff;
        let first = arg_word;
        for offset in 0..count {
            argument_registers.push(first.checked_add(offset)?);
        }
    } else {
        let count = usize::from((insn >> 12) & 0x0f);
        if count > 5 {
            return None;
        }
        let encoded = [
            arg_word & 0x000f,
            (arg_word >> 4) & 0x000f,
            (arg_word >> 8) & 0x000f,
            (arg_word >> 12) & 0x000f,
            (insn >> 8) & 0x000f,
        ];
        for reg in encoded.into_iter().take(count) {
            argument_registers.push(reg);
        }
    }
    Some(CompiledInvoke {
        pc: u32::try_from(pc).ok()?,
        kind,
        range,
        method_index,
        argument_registers,
        declaring_class_descriptor: None,
        can_direct_call: true,
    })
}

#[cfg(test)]
pub fn decode_object_subset(instructions: &[u16]) -> Option<Vec<ObjectOp>> {
    decode_object_subset_with_meta(instructions).map(|(ops, _)| ops)
}

pub fn decode_object_subset_with_meta(
    instructions: &[u16],
) -> Option<(Vec<ObjectOp>, CompiledMeta)> {
    let mut ops = Vec::new();
    let mut invokes = Vec::new();
    let mut op_start_unit = Vec::new();
    let mut pending_targets: Vec<(usize, usize)> = Vec::new();
    let mut pc = 0usize;
    while pc < instructions.len() {
        let insn = instructions[pc];
        let opcode = (insn & 0x00ff) as u8;
        op_start_unit.push(pc);
        match opcode {
            0x12 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let literal = sign_extend_4(((insn >> 12) & 0x0f) as u8);
                ops.push(ObjectOp::Const { dst, literal });
                pc += 1;
            }
            0x13 => {
                let dst = u16::from((insn >> 8) as u8);
                let literal = i32::from(*instructions.get(pc + 1)? as i16);
                ops.push(ObjectOp::Const { dst, literal });
                pc += 2;
            }
            0x90 | 0x91 | 0x92 | 0x95 | 0x96 | 0x97 | 0x98 | 0x99 | 0x9a => {
                let dst = u16::from((insn >> 8) as u8);
                let regs = *instructions.get(pc + 1)?;
                let a = regs & 0x00ff;
                let b = regs >> 8;
                let kind = int_binop_kind(opcode)?;
                ops.push(ObjectOp::BinOp { dst, a, b, kind });
                pc += 2;
            }
            0x01 | 0x07 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let src = u16::from((insn >> 12) & 0x0f);
                ops.push(ObjectOp::Move { dst, src });
                pc += 1;
            }
            0x02 | 0x08 => {
                let dst = u16::from((insn >> 8) as u8);
                let src = *instructions.get(pc + 1)?;
                ops.push(ObjectOp::Move { dst, src });
                pc += 2;
            }
            0x20 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let reg = u16::from((insn >> 12) & 0x0f);
                let type_index = u32::from(*instructions.get(pc + 1)?);
                ops.push(ObjectOp::InstanceOf {
                    dst,
                    reg,
                    type_index,
                    pc: u32::try_from(pc).ok()?,
                });
                pc += 2;
            }
            0x52 | 0x55 | 0x56 | 0x57 | 0x58 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let obj = u16::from((insn >> 12) & 0x0f);
                let field_index = u32::from(*instructions.get(pc + 1)?);
                ops.push(ObjectOp::IgetInt {
                    dst,
                    obj,
                    field_index,
                    pc: u32::try_from(pc).ok()?,
                });
                pc += 2;
            }
            0x54 => {
                let dst = u16::from((insn >> 8) & 0x0f);
                let obj = u16::from((insn >> 12) & 0x0f);
                let field_index = u32::from(*instructions.get(pc + 1)?);
                ops.push(ObjectOp::IgetObject {
                    dst,
                    obj,
                    field_index,
                    pc: u32::try_from(pc).ok()?,
                });
                pc += 2;
            }
            0x28 => {
                let offset = (insn >> 8) as u8 as i8 as isize;
                let target = pc.checked_add_signed(offset)?;
                pending_targets.push((ops.len(), target));
                ops.push(ObjectOp::Goto { target: 0 });
                pc += 1;
            }
            // cite: art interpreter_switch_impl-inl.h#IF_LT, IF_GE, IF_GT, IF_LE
            0x34..=0x37 => {
                let a = u16::from((insn >> 8) & 0x0f);
                let b = u16::from((insn >> 12) & 0x0f);
                let offset = *instructions.get(pc + 1)? as i16 as isize;
                let target = pc.checked_add_signed(offset)?;
                let cmp = compare_branch_cmp(opcode)?;
                pending_targets.push((ops.len(), target));
                ops.push(ObjectOp::IfCmp {
                    a,
                    b,
                    cmp,
                    target: 0,
                    pc: pc as u32,
                });
                pc += 2;
            }
            0x3a..=0x3d => {
                let a = u16::from((insn >> 8) as u8);
                let offset = *instructions.get(pc + 1)? as i16 as isize;
                let target = pc.checked_add_signed(offset)?;
                let cmp = zero_branch_cmp(opcode)?;
                pending_targets.push((ops.len(), target));
                ops.push(ObjectOp::IfZero {
                    a,
                    cmp,
                    target: 0,
                    pc: pc as u32,
                });
                pc += 2;
            }
            0x60..=0x66 => return None,
            0x59 | 0x5b | 0x5c | 0x5d | 0x5e | 0x5f => {
                let val = u16::from((insn >> 8) & 0x0f);
                let obj = u16::from((insn >> 12) & 0x0f);
                let field_index = u32::from(*instructions.get(pc + 1)?);
                ops.push(ObjectOp::IputField {
                    val,
                    obj,
                    field_index,
                    pc: u32::try_from(pc).ok()?,
                });
                pc += 2;
            }
            0x0f => {
                let src = u16::from((insn >> 8) as u8);
                ops.push(ObjectOp::Return {
                    src,
                    pc: u32::try_from(pc).ok()?,
                });
                pc += 1;
            }
            0x0e => {
                ops.push(ObjectOp::ReturnVoid);
                pc += 1;
            }
            0x11 => {
                let src = u16::from((insn >> 8) as u8);
                ops.push(ObjectOp::ReturnObject { src });
                pc += 1;
            }
            0x0a | 0x0b | 0x0c => {
                let dst = u16::from((insn >> 8) as u8);
                ops.push(ObjectOp::MoveResult {
                    dst,
                    wide: opcode == 0x0b,
                    pc: u32::try_from(pc).ok()?,
                });
                pc += 1;
            }
            0x6e..=0x72 | 0x74..=0x78 => {
                let invoke_pc = u32::try_from(pc).ok()?;
                let invoke = decode_invoke_metadata(instructions, pc)?;
                invokes.push(invoke);
                ops.push(ObjectOp::Invoke { pc: invoke_pc });
                pc += 3;
            }
            _ => return None,
        }
    }

    let unit_to_op: HashMap<usize, usize> = op_start_unit
        .iter()
        .enumerate()
        .map(|(op_index, unit)| (*unit, op_index))
        .collect();
    for (op_index, target_unit) in pending_targets {
        let resolved = *unit_to_op.get(&target_unit)?;
        match &mut ops[op_index] {
            ObjectOp::Goto { target }
            | ObjectOp::IfCmp { target, .. }
            | ObjectOp::IfZero { target, .. } => *target = resolved,
            _ => return None,
        }
    }
    Some((ops, CompiledMeta::new(HashMap::new(), invokes, 0)))
}

// cite: art stack_map.h#StackMap
// cite: art code_generator.cc#RecordPcInfo
#[derive(Default)]
pub struct CompiledMeta {
    pub deopt: HashMap<u32, Vec<ResumePoint>>,
    pub invokes: Vec<CompiledInvoke>,
    pub invoke_caches: Box<[std::cell::UnsafeCell<JitInvokeCacheSlot>]>,
    pub invoke_targets: Box<[std::cell::UnsafeCell<[Option<Box<dyn std::any::Any>>; 2]>]>,
    pub field_caches: Box<[std::cell::UnsafeCell<JitFieldCacheSlot>]>,
    pub register_count: u16,
    pub direct_safe: u8,
    pub param_kinds: Vec<u8>,
}

impl CompiledMeta {
    pub fn new(
        deopt: HashMap<u32, Vec<ResumePoint>>,
        invokes: Vec<CompiledInvoke>,
        register_count: u16,
    ) -> Self {
        let invoke_caches = invokes
            .iter()
            .map(|inv| {
                let is_virtual = matches!(
                    inv.kind,
                    crate::dex_interpreter::DexInvokeKind::Virtual
                        | crate::dex_interpreter::DexInvokeKind::Interface
                );
                std::cell::UnsafeCell::new(JitInvokeCacheSlot::with_site(
                    inv.pc,
                    is_virtual,
                    &inv.argument_registers,
                ))
            })
            .collect();
        let invoke_targets = (0..invokes.len())
            .map(|_| std::cell::UnsafeCell::new([None, None]))
            .collect();
        Self {
            deopt,
            invokes,
            invoke_caches,
            invoke_targets,
            field_caches: Box::new([]),
            register_count,
            direct_safe: 0,
            param_kinds: Vec::new(),
        }
    }

    pub fn with_param_kinds(mut self, param_kinds: Vec<u8>) -> Self {
        self.param_kinds = param_kinds;
        self
    }

    pub fn set_field_cache_count(&mut self, count: usize) {
        self.field_caches = (0..count)
            .map(|_| std::cell::UnsafeCell::new(JitFieldCacheSlot::default()))
            .collect();
    }

    #[inline]
    pub fn field_caches_ptr(&self) -> *const JitFieldCacheSlot {
        self.field_caches.as_ptr() as *const JitFieldCacheSlot
    }

    #[inline]
    pub fn invoke_caches_ptr(&self) -> *const JitInvokeCacheSlot {
        self.invoke_caches.as_ptr() as *const JitInvokeCacheSlot
    }
}

#[cfg(test)]
enum ObjectJitEntry {
    Counting(u32),
    Compiled(CompiledObjectFn, std::rc::Rc<CompiledMeta>),
    Unsupported,
}

impl JitCache {
    pub fn enable_aot_recording(&mut self) {
        self.record_aot = true;
    }

    // cite: art oat_file.cc#OatFileBase::Setup
    pub fn load_aot_cache(
        &mut self,
        path: &std::path::Path,
        dex_checksum: u64,
        abi: ObjectMethodAbi,
    ) -> usize {
        let Ok(bytes) = std::fs::read(path) else {
            return 0;
        };
        let Some(entries) = deserialize_aot_cache(&bytes, dex_checksum) else {
            return 0;
        };
        if entries.is_empty() {
            return 0;
        }
        let blob_refs: Vec<&CompiledCodeBlob> = entries.iter().map(|(_, b, _)| b).collect();
        let Some(fns) = self.code_slabs.install_batch(&blob_refs, abi) else {
            return 0;
        };
        let count = fns.len();
        for (((dex_idx, code_off), blob, meta), func) in entries.into_iter().zip(fns) {
            let meta = std::rc::Rc::new(meta);
            self.preloaded
                .insert((dex_idx, code_off), (func, std::rc::Rc::clone(&meta)));
            if self.record_aot {
                self.aot_entries.push(((dex_idx, code_off), blob, meta));
            }
        }
        trace::event(
            "jit",
            format!("loaded {count} AOT native methods from {}", path.display()),
        );
        count
    }

    #[inline]
    pub fn preloaded_object(
        &self,
        dex_file_index: usize,
        code_offset: u32,
    ) -> Option<(CompiledObjectFn, std::rc::Rc<CompiledMeta>)> {
        self.preloaded
            .get(&(dex_file_index, code_offset))
            .map(|(f, m)| (*f, std::rc::Rc::clone(m)))
    }

    // cite: art oat_writer.cc#OatWriter::WriteOatDexFiles
    pub fn save_aot_cache(
        &mut self,
        path: &std::path::Path,
        dex_checksum: u64,
        abi: ObjectMethodAbi,
    ) {
        if let Some(bg) = self.bg.as_mut() {
            bg.stop_and_join();
        }
        if self.has_ready() {
            let _ = self.drain_ready(abi);
        }
        if !self.aot_dirty || self.aot_entries.is_empty() {
            return;
        }
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return;
            }
        }
        let bytes = serialize_aot_cache(dex_checksum, &self.aot_entries);
        let tmp_path = path.with_extension("wart.tmp");
        if std::fs::write(&tmp_path, &bytes).is_ok() && std::fs::rename(&tmp_path, path).is_ok() {
            self.aot_dirty = false;
            if let Some(parent) = path.parent() {
                if let Ok(entries) = std::fs::read_dir(parent) {
                    let keep_name = path.file_name();
                    for entry in entries.flatten() {
                        let name = entry.file_name();
                        if Some(name.as_os_str()) == keep_name {
                            continue;
                        }
                        if let Some(s) = name.to_str() {
                            if s.starts_with("dex3oat_native_") && s.ends_with(".wart") {
                                let _ = std::fs::remove_file(entry.path());
                            }
                        }
                    }
                }
            }
            trace::event(
                "jit",
                format!(
                    "saved {} AOT native methods ({} bytes) to {}",
                    self.aot_entries.len(),
                    bytes.len(),
                    path.display()
                ),
            );
        } else {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }

    #[inline]
    pub fn has_ready(&self) -> bool {
        self.bg
            .as_ref()
            .is_some_and(BackgroundObjectCompiler::has_ready)
    }

    pub fn submit_object_ops_async(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        first_param_reg: u16,
        ops: Vec<ObjectOp>,
        meta: CompiledMeta,
    ) -> bool {
        let key = (dex_file_index, code_offset);
        if self.pending_meta.contains_key(&key) {
            return true;
        }
        let invokes: Vec<SendInvoke> = meta.invokes.iter().map(SendInvoke::from).collect();
        let param_kinds = meta.param_kinds.clone();
        let bg = self.bg.get_or_insert_with(BackgroundObjectCompiler::new);
        if !bg.submit(CompileJob {
            key,
            ops,
            first_param_reg,
            param_kinds,
            invokes,
        }) {
            return false;
        }
        self.pending_meta.insert(key, meta);
        true
    }

    #[cfg(test)]
    pub fn submit_object_async(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        first_param_reg: u16,
        dex3oat_ops: impl FnOnce() -> Option<(Vec<ObjectOp>, CompiledMeta)>,
    ) -> bool {
        let key = (dex_file_index, code_offset);
        if self.pending_meta.contains_key(&key) {
            return true;
        }
        let Some((ops, meta)) =
            dex3oat_ops().or_else(|| decode_object_subset_with_meta(instructions))
        else {
            return false;
        };
        self.submit_object_ops_async(dex_file_index, code_offset, first_param_reg, ops, meta)
    }

    pub fn drain_ready(
        &mut self,
        abi: ObjectMethodAbi,
    ) -> Vec<(
        (usize, u32),
        Option<(CompiledObjectFn, std::rc::Rc<CompiledMeta>)>,
    )> {
        let Some(bg) = self.bg.as_ref() else {
            return Vec::new();
        };
        if !bg.has_ready() {
            return Vec::new();
        }
        let done = bg.drain_done();
        if done.is_empty() {
            return Vec::new();
        }
        let mut ready_blobs: Vec<((usize, u32), CompiledCodeBlob, CompiledMeta)> = Vec::new();
        let mut results: Vec<(
            (usize, u32),
            Option<(CompiledObjectFn, std::rc::Rc<CompiledMeta>)>,
        )> = Vec::with_capacity(done.len());
        for item in done {
            let Some(mut meta) = self.pending_meta.remove(&item.key) else {
                continue;
            };
            match item.blob {
                Some(blob) => {
                    meta.register_count = meta.register_count.max(blob.min_regs);
                    meta.set_field_cache_count(blob.field_sites);
                    meta.direct_safe = blob.direct_safe;
                    ready_blobs.push((item.key, blob, meta));
                }
                None => {
                    results.push((item.key, None));
                }
            }
        }
        if !ready_blobs.is_empty() {
            let blob_refs: Vec<&CompiledCodeBlob> = ready_blobs.iter().map(|(_, b, _)| b).collect();
            if let Some(fns) = self.code_slabs.install_batch(&blob_refs, abi) {
                for ((key, blob, meta), func) in ready_blobs.into_iter().zip(fns) {
                    trace::event(
                        "jit",
                        format!("compiled object method dex={} offset={}", key.0, key.1),
                    );
                    let meta = std::rc::Rc::new(meta);
                    if self.record_aot {
                        self.aot_entries
                            .push((key, blob, std::rc::Rc::clone(&meta)));
                        self.aot_dirty = true;
                    }
                    results.push((key, Some((func, meta))));
                }
            } else {
                for (key, _, _) in ready_blobs {
                    results.push((key, None));
                }
            }
        }
        results
    }

    pub fn compile_object_ops_now(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        first_param_reg: u16,
        abi: ObjectMethodAbi,
        ops: Vec<ObjectOp>,
        mut deopt_map: CompiledMeta,
    ) -> Option<(CompiledObjectFn, std::rc::Rc<CompiledMeta>)> {
        if self.blob_compiler.is_none() {
            self.blob_compiler = BlobCompiler::new();
        }
        let send_invokes: Vec<SendInvoke> =
            deopt_map.invokes.iter().map(SendInvoke::from).collect();
        let blob = self.blob_compiler.as_mut()?.compile(
            &ops,
            first_param_reg,
            &deopt_map.param_kinds,
            &send_invokes,
        )?;
        let compiled = self.code_slabs.install_one(&blob, abi)?;
        deopt_map.register_count = deopt_map.register_count.max(blob.min_regs);
        deopt_map.set_field_cache_count(blob.field_sites);
        deopt_map.direct_safe = blob.direct_safe;
        let meta = std::rc::Rc::new(deopt_map);
        if self.record_aot {
            self.aot_entries.push((
                (dex_file_index, code_offset),
                blob,
                std::rc::Rc::clone(&meta),
            ));
            self.aot_dirty = true;
        }
        trace::event(
            "jit",
            format!("compiled object method dex={dex_file_index} offset={code_offset}"),
        );
        Some((compiled, meta))
    }

    #[cfg(test)]
    pub fn compile_object_now(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        first_param_reg: u16,
        abi: ObjectMethodAbi,
        dex3oat_ops: impl FnOnce() -> Option<(Vec<ObjectOp>, CompiledMeta)>,
    ) -> Option<(CompiledObjectFn, std::rc::Rc<CompiledMeta>)> {
        let (ops, deopt_map) =
            dex3oat_ops().or_else(|| decode_object_subset_with_meta(instructions))?;
        self.compile_object_ops_now(
            dex_file_index,
            code_offset,
            first_param_reg,
            abi,
            ops,
            deopt_map,
        )
    }

    #[cfg(test)]
    pub fn resolve_or_compile_object(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        first_param_reg: u16,
        abi: ObjectMethodAbi,
        dex3oat_ops: impl FnOnce() -> Option<(Vec<ObjectOp>, CompiledMeta)>,
    ) -> Option<(CompiledObjectFn, std::rc::Rc<CompiledMeta>)> {
        let key = (dex_file_index, code_offset);
        match self.object_entries.get_mut(&key) {
            Some(ObjectJitEntry::Compiled(compiled, meta)) => {
                Some((*compiled, std::rc::Rc::clone(meta)))
            }
            Some(ObjectJitEntry::Unsupported) => None,
            Some(ObjectJitEntry::Counting(count)) => {
                *count += 1;
                if *count < hot_method_threshold() {
                    return None;
                }
                let compiled = self.compile_object_now(
                    dex_file_index,
                    code_offset,
                    instructions,
                    first_param_reg,
                    abi,
                    dex3oat_ops,
                );
                match compiled {
                    Some((compiled, meta)) => {
                        self.object_entries.insert(
                            key,
                            ObjectJitEntry::Compiled(compiled, std::rc::Rc::clone(&meta)),
                        );
                        Some((compiled, meta))
                    }
                    None => {
                        self.object_entries.insert(key, ObjectJitEntry::Unsupported);
                        None
                    }
                }
            }
            None => {
                self.object_entries.insert(key, ObjectJitEntry::Counting(1));
                None
            }
        }
    }

    #[cfg(test)]
    pub fn run_object(
        &mut self,
        dex_file_index: usize,
        code_offset: u32,
        instructions: &[u16],
        first_param_reg: u16,
        abi: ObjectMethodAbi,
    ) -> Option<CompiledObjectFn> {
        self.resolve_or_compile_object(
            dex_file_index,
            code_offset,
            instructions,
            first_param_reg,
            abi,
            || None,
        )
        .map(|(compiled, _)| compiled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bytecode() -> Vec<u16> {
        vec![0x5012, 0x0113, 0x0025, 0x0090, 0x0100, 0x000f]
    }

    #[test]
    fn jit_cache_warms_up_then_compiles_and_dispatches() {
        let mut cache = JitCache::new();
        let code = sample_bytecode();
        for _ in 0..(HOT_METHOD_THRESHOLD - 1) {
            assert_eq!(cache.run(0, 100, &code, 2, &[0, 0]), None);
        }
        assert_eq!(cache.run(0, 100, &code, 2, &[0, 0]), Some(42));
        assert_eq!(cache.run(0, 100, &code, 2, &[0, 0]), Some(42));
    }

    #[test]
    fn jit_cache_sticky_rejects_unsupported_methods() {
        let mut cache = JitCache::new();
        let code = vec![0x000f, 0x006e];
        for _ in 0..(HOT_METHOD_THRESHOLD + 3) {
            assert_eq!(cache.run(0, 200, &code, 1, &[0]), None);
        }
    }

    #[test]
    fn decodes_and_runs_real_dex_bytecode_end_to_end() {
        let bytecode: Vec<u16> = vec![0x5012, 0x0113, 0x0025, 0x0090, 0x0100, 0x000f];
        let ops = decode_integer_subset(&bytecode).expect("subset should decode");
        assert_eq!(
            ops,
            vec![
                JitOp::Const { dst: 0, literal: 5 },
                JitOp::Const {
                    dst: 1,
                    literal: 37
                },
                JitOp::BinOp {
                    dst: 0,
                    a: 0,
                    b: 1,
                    kind: JitBinOp::Add,
                },
                JitOp::Return { src: 0 },
            ]
        );
        let compiled = compile(&ops, 2).expect("decoded subset should compile");
        assert_eq!(compiled.call(&[0, 0]), 42);
    }

    #[test]
    fn decode_rejects_unsupported_opcode() {
        assert!(decode_integer_subset(&[0x000f, 0x006e]).is_none());
    }

    #[test]
    fn decodes_branches_and_resolves_targets_to_op_indices() {
        let bytecode: Vec<u16> = vec![0x003d, 0x0004, 0x0191, 0x0001, 0x000f];
        let ops = decode_integer_subset(&bytecode).expect("should decode");
        assert_eq!(
            ops[0],
            JitOp::IfZero {
                a: 0,
                cmp: JitCmp::Le,
                target: 2,
            }
        );
        assert_eq!(ops[2], JitOp::Return { src: 0 });
    }

    #[test]
    fn decode_rejects_branch_into_instruction_middle() {
        let bytecode: Vec<u16> = vec![0x0013, 0x0007, 0xff28];
        assert!(decode_integer_subset(&bytecode).is_none());
    }

    #[test]
    fn compiles_and_runs_integer_arithmetic() {
        let ops = vec![
            JitOp::Const { dst: 0, literal: 5 },
            JitOp::Const {
                dst: 1,
                literal: 37,
            },
            JitOp::BinOp {
                dst: 0,
                a: 0,
                b: 1,
                kind: JitBinOp::Add,
            },
            JitOp::Return { src: 0 },
        ];
        let compiled = compile(&ops, 2).expect("subset should compile");
        assert_eq!(compiled.call(&[0, 0]), 42);
    }

    #[test]
    fn reads_input_registers_and_multiplies() {
        let ops = vec![
            JitOp::BinOp {
                dst: 2,
                a: 0,
                b: 1,
                kind: JitBinOp::Mul,
            },
            JitOp::Return { src: 2 },
        ];
        let compiled = compile(&ops, 3).expect("subset should compile");
        assert_eq!(compiled.call(&[6, 7, 0]), 42);
        assert_eq!(compiled.call(&[9, 9, 0]), 81);
    }

    #[test]
    fn rejects_out_of_range_registers() {
        let ops = vec![JitOp::Return { src: 5 }];
        assert!(compile(&ops, 2).is_none());
    }

    #[test]
    fn rejects_stream_without_return() {
        let ops = vec![JitOp::Const { dst: 0, literal: 1 }];
        assert!(compile(&ops, 1).is_none());
    }

    #[test]
    fn compiles_and_runs_a_loop_with_conditional_branch() {
        let ops = vec![
            JitOp::Const { dst: 1, literal: 0 },
            JitOp::IfZero {
                a: 0,
                cmp: JitCmp::Le,
                target: 5,
            },
            JitOp::BinOp {
                dst: 1,
                a: 1,
                b: 0,
                kind: JitBinOp::Add,
            },
            JitOp::BinOp {
                dst: 0,
                a: 0,
                b: 2,
                kind: JitBinOp::Sub,
            },
            JitOp::Goto { target: 1 },
            JitOp::Return { src: 1 },
        ];
        let compiled = compile(&ops, 3).expect("loop should compile");
        assert_eq!(compiled.call(&[5, 0, 1]), 15);
        assert_eq!(compiled.call(&[10, 0, 1]), 55);
        assert_eq!(compiled.call(&[0, 0, 1]), 0);
    }

    #[test]
    fn compiles_forward_conditional_branch() {
        let ops = vec![
            JitOp::IfCmp {
                a: 0,
                b: 1,
                cmp: JitCmp::Ge,
                target: 3,
            },
            JitOp::Move { dst: 2, src: 1 },
            JitOp::Goto { target: 4 },
            JitOp::Move { dst: 2, src: 0 },
            JitOp::Return { src: 2 },
        ];
        let compiled = compile(&ops, 3).expect("branch should compile");
        assert_eq!(compiled.call(&[3, 8, 0]), 8);
        assert_eq!(compiled.call(&[9, 4, 0]), 9);
        assert_eq!(compiled.call(&[5, 5, 0]), 5);
    }

    #[test]
    fn rejects_branch_target_out_of_range() {
        let ops = vec![JitOp::Goto { target: 99 }, JitOp::Return { src: 0 }];
        assert!(compile(&ops, 1).is_none());
    }

    #[test]
    fn compiles_literal_and_unary_integer_ops() {
        let ops = vec![
            JitOp::BinOpLit {
                dst: 1,
                src: 0,
                literal: 10,
                kind: JitLitOp::Add,
            },
            JitOp::BinOpLit {
                dst: 1,
                src: 1,
                literal: 100,
                kind: JitLitOp::RSub,
            },
            JitOp::BinOpLit {
                dst: 1,
                src: 1,
                literal: 3,
                kind: JitLitOp::Mul,
            },
            JitOp::UnOp {
                dst: 1,
                src: 1,
                kind: JitUnOp::Neg,
            },
            JitOp::UnOp {
                dst: 1,
                src: 1,
                kind: JitUnOp::Not,
            },
            JitOp::Return { src: 1 },
        ];
        let compiled = compile(&ops, 2).expect("should compile");
        let expected = {
            let mut v: i32 = 5;
            v = v.wrapping_add(10);
            v = 100i32.wrapping_sub(v);
            v = v.wrapping_mul(3);
            v = v.wrapping_neg();
            v = !v;
            v
        };
        assert_eq!(compiled.call(&[5, 0]), expected);
        assert_eq!(expected, 254);
    }

    // cite: art dex_instruction_list.h#SHL_INT_LIT8, SHR_INT_LIT8, USHR_INT_LIT8
    #[test]
    fn art_int_lit8_shift_ops_mask_the_literal_amount() {
        let decoded = decode_integer_subset(&[0x01e0, 0x2800, 0x010f]).expect("decode");
        assert_eq!(
            decoded,
            vec![
                JitOp::BinOpLit {
                    dst: 1,
                    src: 0,
                    literal: 40,
                    kind: JitLitOp::Shl,
                },
                JitOp::Return { src: 1 },
            ]
        );
        for (kind, input, literal, expected) in [
            (JitLitOp::Shl, 1, 40, 256),
            (JitLitOp::Shr, -256, 36, -16),
            (JitLitOp::Ushr, -1, 33, i32::MAX),
        ] {
            let ops = vec![
                JitOp::BinOpLit {
                    dst: 1,
                    src: 0,
                    literal,
                    kind,
                },
                JitOp::Return { src: 1 },
            ];
            let compiled = compile(&ops, 2).expect("compile");
            assert_eq!(compiled.call(&[input, 0]), expected);
        }
    }

    #[test]
    fn compiles_bitwise_and_shift_ops() {
        let and = |a, b| a & b;
        for &(kind, cl) in &[
            (JitBinOp::And, and as fn(i32, i32) -> i32),
            (JitBinOp::Or, (|a, b| a | b) as fn(i32, i32) -> i32),
            (JitBinOp::Xor, (|a, b| a ^ b) as fn(i32, i32) -> i32),
        ] {
            let ops = vec![
                JitOp::BinOp {
                    dst: 2,
                    a: 0,
                    b: 1,
                    kind,
                },
                JitOp::Return { src: 2 },
            ];
            let compiled = compile(&ops, 3).unwrap();
            assert_eq!(compiled.call(&[0xF0, 0x0F, 0]), cl(0xF0, 0x0F));
        }
        for &(kind, cl) in &[
            (
                JitBinOp::Shl,
                (|a: i32, s: i32| a.wrapping_shl((s & 0x1f) as u32)) as fn(i32, i32) -> i32,
            ),
            (
                JitBinOp::Shr,
                (|a: i32, s: i32| a.wrapping_shr((s & 0x1f) as u32)) as fn(i32, i32) -> i32,
            ),
            (
                JitBinOp::Ushr,
                (|a: i32, s: i32| ((a as u32).wrapping_shr((s & 0x1f) as u32)) as i32)
                    as fn(i32, i32) -> i32,
            ),
        ] {
            let ops = vec![
                JitOp::BinOp {
                    dst: 2,
                    a: 0,
                    b: 1,
                    kind,
                },
                JitOp::Return { src: 2 },
            ];
            let compiled = compile(&ops, 3).unwrap();
            assert_eq!(compiled.call(&[-16, 3, 0]), cl(-16, 3));
            assert_eq!(compiled.call(&[-16, 33, 0]), cl(-16, 33));
        }
    }

    extern "C" fn add_ctx_counter(ctx: *mut std::ffi::c_void, arg: i32) -> i32 {
        let counter = unsafe { &mut *(ctx as *mut i32) };
        *counter += 1;
        *counter + arg
    }

    #[repr(C)]
    #[repr(C)]
    struct MockEnv {
        invoked: u8,
        is_direct: u8,
        direct_depth: u8,
        _pad: u8,
        regs: [i32; 8],
        fields: std::collections::HashMap<u32, i32>,
        returned: Option<i32>,
        returned_void: bool,
        handoff: Option<u32>,
        last_result: Option<i32>,
        invoked_at: Vec<u32>,
        park_at: Option<u32>,
        regs_at_invoke: Option<[i32; 8]>,
    }

    fn mock_env(regs: [i32; 8], fields: &[(u32, i32)]) -> MockEnv {
        MockEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
            regs,
            fields: fields.iter().copied().collect(),
            returned: None,
            returned_void: false,
            handoff: None,
            last_result: None,
            invoked_at: Vec::new(),
            park_at: None,
            regs_at_invoke: None,
        }
    }

    extern "C" fn mock_get_int(env: *mut std::ffi::c_void, reg: u32, _pc: u32) -> i64 {
        let env = unsafe { &*(env as *const MockEnv) };
        i64::from(env.regs[reg as usize] as u32)
    }
    extern "C" fn mock_set_int(env: *mut std::ffi::c_void, reg: u32, val: i32) {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[reg as usize] = val;
    }
    extern "C" fn mock_get_long(
        env: *mut std::ffi::c_void,
        reg: u32,
        _pc: u32,
        status: *mut i32,
    ) -> i64 {
        let env = unsafe { &*(env as *const MockEnv) };
        unsafe { *status = 0 };
        i64::from(env.regs[reg as usize])
    }
    extern "C" fn mock_set_long(env: *mut std::ffi::c_void, reg: u32, val: i64) {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[reg as usize] = val as i32;
    }
    extern "C" fn mock_get_float_bits(env: *mut std::ffi::c_void, reg: u32, _pc: u32) -> i64 {
        let env = unsafe { &*(env as *const MockEnv) };
        i64::from(env.regs[reg as usize] as u32)
    }
    extern "C" fn mock_set_float_bits(env: *mut std::ffi::c_void, reg: u32, bits: i32) {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[reg as usize] = bits;
    }
    extern "C" fn mock_aget(
        env: *mut std::ffi::c_void,
        dst: u32,
        _array: u32,
        _index: u32,
        _pc: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[dst as usize] = 0;
        0
    }
    extern "C" fn mock_iget_int(
        env: *mut std::ffi::c_void,
        dst: u32,
        _obj: u32,
        field_index: u32,
        _pc: u32,
        _site: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        match env.fields.get(&field_index) {
            Some(v) => {
                env.regs[dst as usize] = *v;
                0
            }
            None => 1,
        }
    }
    extern "C" fn mock_move(env: *mut std::ffi::c_void, dst: u32, src: u32) {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[dst as usize] = env.regs[src as usize];
    }
    extern "C" fn mock_iget_object(
        env: *mut std::ffi::c_void,
        dst: u32,
        obj: u32,
        field_index: u32,
        pc: u32,
        site: u32,
    ) -> i32 {
        mock_iget_int(env, dst, obj, field_index, pc, site)
    }
    extern "C" fn mock_iput_field(
        env: *mut std::ffi::c_void,
        val: u32,
        _obj: u32,
        field_index: u32,
        _pc: u32,
        _site: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.fields.insert(field_index, env.regs[val as usize]);
        0
    }
    extern "C" fn mock_sget_site(
        env: *mut std::ffi::c_void,
        dst: u32,
        field_index: u32,
        _pc: u32,
        _site: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        match env.fields.get(&field_index) {
            Some(v) => {
                env.regs[dst as usize] = *v;
                0
            }
            None => 1,
        }
    }
    extern "C" fn mock_new_array(
        env: *mut std::ffi::c_void,
        dst: u32,
        size: u32,
        type_index: u32,
        _pc: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[dst as usize] = (type_index as i32) * 100 + env.regs[size as usize];
        0
    }
    extern "C" fn mock_sput(
        env: *mut std::ffi::c_void,
        val: u32,
        field_index: u32,
        _pc: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.fields.insert(field_index, env.regs[val as usize]);
        0
    }
    extern "C" fn mock_frem(a: f32, b: f32) -> f32 {
        a % b
    }
    extern "C" fn mock_drem(a: f64, b: f64) -> f64 {
        a % b
    }
    extern "C" fn mock_filled_new_array(
        _env: *mut std::ffi::c_void,
        _pc: u32,
        _packed_result: u32,
    ) -> i32 {
        0
    }
    extern "C" fn mock_fill_array_data(_env: *mut std::ffi::c_void, _array: u32, _pc: u32) -> i32 {
        0
    }
    extern "C" fn mock_values_eq(env: *mut std::ffi::c_void, a: u32, b: u32, _pc: u32) -> i32 {
        let env = unsafe { &*(env as *const MockEnv) };
        i32::from(env.regs[a as usize] == env.regs[b as usize])
    }
    extern "C" fn mock_enum_ordinal(_env: *mut std::ffi::c_void, _obj: u32, _pc: u32) -> i64 {
        -1
    }
    extern "C" fn mock_enum_compare_to(
        _env: *mut std::ffi::c_void,
        _dst: u32,
        _a: u32,
        _b: u32,
        _pc: u32,
    ) -> i32 {
        1
    }
    extern "C" fn mock_invoke(env: *mut std::ffi::c_void, pc: u32, _packed_result: u32) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.invoked_at.push(pc);
        env.regs_at_invoke = Some(env.regs);
        env.handoff = Some(pc);
        1
    }
    extern "C" fn mock_iget_long(
        env: *mut std::ffi::c_void,
        dst: u32,
        _obj: u32,
        field_index: u32,
        _pc: u32,
        _site: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        match env.fields.get(&field_index) {
            Some(v) => {
                env.regs[dst as usize] = *v;
                0
            }
            None => 1,
        }
    }
    extern "C" fn mock_array_length(
        env: *mut std::ffi::c_void,
        dst: u32,
        array: u32,
        _pc: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[dst as usize] = env.regs[array as usize];
        0
    }
    extern "C" fn mock_aput(
        _env: *mut std::ffi::c_void,
        _array: u32,
        _index: u32,
        _src: u32,
        _pc: u32,
    ) -> i32 {
        0
    }
    extern "C" fn mock_check_cast(
        _env: *mut std::ffi::c_void,
        _reg: u32,
        _type_index: u32,
        _pc: u32,
        _site: u32,
    ) -> i32 {
        0
    }
    extern "C" fn mock_move_result(
        env: *mut std::ffi::c_void,
        dst: u32,
        _wide: u32,
        _pc: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        match env.last_result.take() {
            Some(value) => {
                env.regs[dst as usize] = value;
                0
            }
            None => 1,
        }
    }
    extern "C" fn mock_return_int(env: *mut std::ffi::c_void, src: u32, _pc: u32) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.returned = Some(env.regs[src as usize]);
        0
    }
    extern "C" fn mock_return_void(env: *mut std::ffi::c_void) {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.returned_void = true;
    }
    extern "C" fn mock_return_object(env: *mut std::ffi::c_void, src: u32) {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.returned = Some(env.regs[src as usize]);
    }
    extern "C" fn mock_new_like(env: *mut std::ffi::c_void, dst: u32, index: u32, _pc: u32) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[dst as usize] = index as i32;
        0
    }
    extern "C" fn mock_instance_of(
        env: *mut std::ffi::c_void,
        dst: u32,
        reg: u32,
        type_index: u32,
        _pc: u32,
        _site: u32,
    ) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.regs[dst as usize] = i32::from(env.regs[reg as usize] == type_index as i32);
        0
    }
    extern "C" fn mock_bail(env: *mut std::ffi::c_void, pc: u32) -> i32 {
        let env = unsafe { &mut *(env as *mut MockEnv) };
        env.handoff = Some(pc);
        1
    }
    extern "C" fn mock_direct_finish(_env: *mut std::ffi::c_void, exit_status: i32) -> i32 {
        exit_status
    }
    extern "C" fn mock_take_direct_return(
        _env: *mut std::ffi::c_void,
        _callee_env: *mut std::ffi::c_void,
        _packed_result: u32,
        _pc: u32,
        d_status: i32,
    ) -> i32 {
        d_status
    }

    fn mock_abi() -> ObjectMethodAbi {
        ObjectMethodAbi {
            get_int: mock_get_int,
            set_int: mock_set_int,
            get_long: mock_get_long,
            set_long: mock_set_long,
            get_float_bits: mock_get_float_bits,
            set_float_bits: mock_set_float_bits,
            iget_int: mock_iget_int,
            aget: mock_aget,
            aget_wide: mock_aget,
            move_reg: mock_move,
            iget_object: mock_iget_object,
            iget_long: mock_iget_long,
            array_length: mock_array_length,
            aput: mock_aput,
            check_cast: mock_check_cast,
            iput_field: mock_iput_field,
            sget_int: mock_sget_site,
            sget_object: mock_sget_site,
            sget_long: mock_sget_site,
            sput_field: mock_sput,
            frem: mock_frem,
            drem: mock_drem,
            filled_new_array: mock_filled_new_array,
            fill_array_data: mock_fill_array_data,
            values_eq: mock_values_eq,
            enum_ordinal: mock_enum_ordinal,
            enum_compare_to: mock_enum_compare_to,
            invoke: mock_invoke,
            move_result: mock_move_result,
            return_int: mock_return_int,
            return_void: mock_return_void,
            return_object: mock_return_object,
            new_instance: mock_new_like,
            new_array: mock_new_array,
            const_string: mock_new_like,
            const_class: mock_new_like,
            instance_of: mock_instance_of,
            bail: mock_bail,
            direct_finish: mock_direct_finish,
            take_direct_return: mock_take_direct_return,
        }
    }

    #[test]
    fn object_method_with_field_write() {
        let ops = vec![
            ObjectOp::IputField {
                val: 0,
                obj: 1,
                field_index: 5,
                pc: 0,
            },
            ObjectOp::Return { src: 0, pc: 0 },
        ];
        let abi = mock_abi();
        let compiled = compile_object_method(&ops, 100, abi).expect("should compile");
        let mut env = mock_env([99, 0, 0, 0, 0, 0, 0, 0], &[]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 0);
        assert_eq!(env.returned, Some(99));
        assert_eq!(env.fields.get(&5), Some(&99));
    }

    #[test]
    fn object_decode_accepts_iput() {
        assert!(decode_object_subset(&[0x1059, 0x0005, 0x000f]).is_some());
        assert!(decode_object_subset(&[0x105a, 0x0005, 0x000f]).is_none());
    }

    // cite: art nterp.cc#NterpGetStaticField
    #[test]
    fn object_decode_rejects_static_get_that_can_run_class_initialization() {
        for opcode in 0x60..=0x66 {
            assert!(decode_object_subset(&[opcode, 0x0005, 0x000f]).is_none());
        }
    }

    #[test]
    fn object_method_with_control_flow() {
        let ops = vec![
            ObjectOp::IgetInt {
                dst: 0,
                obj: 3,
                field_index: 1,
                pc: 0,
            },
            ObjectOp::IgetInt {
                dst: 1,
                obj: 3,
                field_index: 2,
                pc: 0,
            },
            ObjectOp::IfCmp {
                a: 0,
                b: 1,
                cmp: JitCmp::Ge,
                target: 4,
                pc: 0,
            },
            ObjectOp::Return { src: 1, pc: 0 },
            ObjectOp::Return { src: 0, pc: 0 },
        ];
        let abi = mock_abi();
        let compiled = compile_object_method(&ops, 100, abi).expect("should compile");
        let mut env = mock_env([0; 8], &[(1, 7), (2, 12)]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 0);
        assert_eq!(env.returned, Some(12));
        let mut env2 = mock_env([0; 8], &[(1, 20), (2, 3)]);
        let p2 = &mut env2 as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p2) }, 0);
        assert_eq!(env2.returned, Some(20));
    }

    #[test]
    fn long_stability_rejects_register_reused_as_object_before_wide_result() {
        let ops = vec![
            ObjectOp::SgetObject {
                dst: 0,
                field_index: 0x36fe,
                pc: 0,
            },
            ObjectOp::Invoke { pc: 2 },
            ObjectOp::MoveResult {
                dst: 0,
                wide: true,
                pc: 5,
            },
            ObjectOp::LongConst {
                dst: 2,
                value: 0x0fff_ffff_ffff_ffff,
            },
            ObjectOp::LongBinOp {
                dst: 0,
                a: 0,
                b: 2,
                kind: JitLongBinOp::And,
            },
            ObjectOp::Return { src: 0, pc: 12 },
        ];
        let stable = object_int_stable_registers(&ops, 4, &[]);
        let long_stable = object_long_stable_registers(&ops, &stable, 4, &[]);
        assert!(!long_stable[0]);
        assert!(!long_stable[1]);
        assert!(long_stable[2]);
        let compiled = compile_object_method(&ops, 4, mock_abi()).expect("compile");
        let mut env = mock_env([0; 8], &[(0x36fe, 77)]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 1);
        assert_eq!(env.regs_at_invoke.expect("invoke ran")[0], 77);
    }

    #[test]
    fn shadowed_registers_are_flushed_to_frame_before_an_invoke() {
        let ops = vec![
            ObjectOp::Const { dst: 0, literal: 7 },
            ObjectOp::BinOp {
                dst: 0,
                a: 0,
                b: 0,
                kind: JitBinOp::Add,
            },
            ObjectOp::Invoke { pc: 3 },
            ObjectOp::MoveResult {
                dst: 2,
                wide: false,
                pc: 6,
            },
            ObjectOp::Return { src: 2, pc: 7 },
        ];
        assert!(object_int_stable_registers(&ops, 100, &[])[0]);
        assert!(!object_int_stable_registers(&ops, 100, &[])[2]);
        let compiled = compile_object_method(&ops, 0, mock_abi()).expect("compile");
        let mut env = mock_env([0; 8], &[]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 1);
        assert_eq!(env.regs_at_invoke.expect("invoke ran")[0], 14);
        assert_eq!(env.handoff, Some(3));
        assert_eq!(env.returned, None);
    }

    // cite: art dex_instruction_list.h#THROW
    #[test]
    fn art_throw_block_bails_only_when_reached() {
        let ops = vec![
            ObjectOp::IfZero {
                a: 0,
                cmp: JitCmp::Eq,
                target: 3,
                pc: 0,
            },
            ObjectOp::Const { dst: 1, literal: 9 },
            ObjectOp::Return { src: 1, pc: 2 },
            ObjectOp::Bail { pc: 8 },
        ];
        let compiled = compile_object_method(&ops, 0, mock_abi()).expect("compile");

        let mut normal = mock_env([1, 0, 0, 0, 0, 0, 0, 0], &[]);
        let normal_ptr = &mut normal as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(normal_ptr) }, 0);
        assert_eq!(normal.returned, Some(9));
        assert_eq!(normal.handoff, None);

        let mut thrown = mock_env([0, 0, 0, 0, 0, 0, 0, 0], &[]);
        let thrown_ptr = &mut thrown as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(thrown_ptr) }, 1);
        assert_eq!(thrown.returned, None);
        assert_eq!(thrown.handoff, Some(8));
    }

    // cite: art interpreter_switch_impl-inl.h#HandleCmpl, HandleCmpg
    #[test]
    fn object_method_compares_float_with_nan_bias() {
        let cmpl = compile_object_method(
            &[
                ObjectOp::CmpFloat {
                    dst: 0,
                    a: 1,
                    b: 2,
                    bias: JitFloatCmpBias::Less,
                    pc: 0,
                },
                ObjectOp::Return { src: 0, pc: 1 },
            ],
            100,
            mock_abi(),
        )
        .expect("compile");
        let cmpg = compile_object_method(
            &[
                ObjectOp::CmpFloat {
                    dst: 0,
                    a: 1,
                    b: 2,
                    bias: JitFloatCmpBias::Greater,
                    pc: 0,
                },
                ObjectOp::Return { src: 0, pc: 1 },
            ],
            100,
            mock_abi(),
        )
        .expect("compile");

        for (left, right, expected) in [(2.0f32, 3.0f32, -1), (3.0, 2.0, 1), (3.0, 3.0, 0)] {
            let mut env = mock_env(
                [
                    0,
                    left.to_bits() as i32,
                    right.to_bits() as i32,
                    0,
                    0,
                    0,
                    0,
                    0,
                ],
                &[],
            );
            let ptr = &mut env as *mut MockEnv as *mut std::ffi::c_void;
            assert_eq!(unsafe { cmpl.call(ptr) }, 0);
            assert_eq!(env.returned, Some(expected));
        }

        let mut cmpl_nan = mock_env(
            [
                0,
                f32::NAN.to_bits() as i32,
                3.0f32.to_bits() as i32,
                0,
                0,
                0,
                0,
                0,
            ],
            &[],
        );
        let cmpl_nan_ptr = &mut cmpl_nan as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { cmpl.call(cmpl_nan_ptr) }, 0);
        assert_eq!(cmpl_nan.returned, Some(-1));

        let mut cmpg_nan = mock_env(
            [
                0,
                f32::NAN.to_bits() as i32,
                3.0f32.to_bits() as i32,
                0,
                0,
                0,
                0,
                0,
            ],
            &[],
        );
        let cmpg_nan_ptr = &mut cmpg_nan as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { cmpg.call(cmpg_nan_ptr) }, 0);
        assert_eq!(cmpg_nan.returned, Some(1));
    }

    #[test]
    fn shadowed_accumulator_loops_with_an_invoke_each_iteration() {
        let ops = vec![
            ObjectOp::Const { dst: 0, literal: 0 },
            ObjectOp::Const { dst: 1, literal: 3 },
            ObjectOp::IfZero {
                a: 1,
                cmp: JitCmp::Le,
                target: 7,
                pc: 0,
            },
            ObjectOp::Invoke { pc: 6 },
            ObjectOp::BinOp {
                dst: 0,
                a: 0,
                b: 1,
                kind: JitBinOp::Add,
            },
            ObjectOp::BinOp {
                dst: 1,
                a: 1,
                b: 5,
                kind: JitBinOp::Sub,
            },
            ObjectOp::Goto { target: 2 },
            ObjectOp::Return { src: 0, pc: 20 },
        ];
        assert!(object_int_stable_registers(&ops, 5, &[])[0]);
        assert!(object_int_stable_registers(&ops, 5, &[])[1]);
        assert!(!object_int_stable_registers(&ops, 5, &[])[5]);
        let compiled = compile_object_method(&ops, 5, mock_abi()).expect("compile");
        let mut env = mock_env([0, 0, 0, 0, 0, 1, 0, 0], &[]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 1);
        assert_eq!(env.invoked_at, vec![6]);
        assert_eq!(env.returned, None);
    }

    #[test]
    fn object_method_executes_through_an_invoke() {
        let bytecode: Vec<u16> = vec![0x1052, 0x0003, 0x106e, 0x0009, 0x0001, 0x000a, 0x000f];
        let ops = decode_object_subset(&bytecode).expect("should decode");
        assert_eq!(
            ops,
            vec![
                ObjectOp::IgetInt {
                    dst: 0,
                    obj: 1,
                    field_index: 3,
                    pc: 0,
                },
                ObjectOp::Invoke { pc: 2 },
                ObjectOp::MoveResult {
                    dst: 0,
                    wide: false,
                    pc: 5,
                },
                ObjectOp::Return { src: 0, pc: 6 },
            ]
        );
        let compiled = compile_object_method(&ops, 100, mock_abi()).expect("should compile");
        let mut env = mock_env([0; 8], &[(3, 55)]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 1);
        assert_eq!(env.invoked_at, vec![2]);
        assert_eq!(env.regs[0], 55);
        assert_eq!(env.returned, None);
    }

    #[test]
    fn object_method_stops_when_an_invoke_parks() {
        let bytecode: Vec<u16> = vec![0x1052, 0x0003, 0x106e, 0x0009, 0x0001, 0x000a, 0x000f];
        let ops = decode_object_subset(&bytecode).expect("should decode");
        let compiled = compile_object_method(&ops, 100, mock_abi()).expect("should compile");
        let mut env = mock_env([0; 8], &[(3, 55)]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 1);
        assert_eq!(env.handoff, Some(2));
        assert_eq!(env.regs[0], 55);
        assert_eq!(env.returned, None);
    }

    #[test]
    fn object_method_returns_void_and_object() {
        let compiled =
            compile_object_method(&[ObjectOp::ReturnVoid], 100, mock_abi()).expect("compile");
        let mut env = mock_env([0; 8], &[]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 0);
        assert!(env.returned_void);
        let compiled = compile_object_method(&[ObjectOp::ReturnObject { src: 2 }], 100, mock_abi())
            .expect("compile");
        let mut env = mock_env([0, 0, 77, 0, 0, 0, 0, 0], &[]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 0);
        assert_eq!(env.returned, Some(77));
    }

    #[test]
    fn object_decode_accepts_returns_and_invoke_forms() {
        assert_eq!(
            decode_object_subset(&[0x000e]).expect("decode"),
            vec![ObjectOp::ReturnVoid]
        );
        assert_eq!(
            decode_object_subset(&[0x0111]).expect("decode"),
            vec![ObjectOp::ReturnObject { src: 1 }]
        );
        let ops = decode_object_subset(&[0x0012, 0x0077, 0x0004, 0x0000, 0x000e]).expect("decode");
        assert_eq!(ops[1], ObjectOp::Invoke { pc: 1 });
        assert!(decode_object_subset(&[0x006e, 0x0009]).is_none());
    }

    #[test]
    fn object_method_executes_instance_of() {
        let bytecode: Vec<u16> = vec![0x1020, 0x0007, 0x000f];
        let ops = decode_object_subset(&bytecode).expect("decode");
        assert_eq!(
            ops,
            vec![
                ObjectOp::InstanceOf {
                    dst: 0,
                    reg: 1,
                    type_index: 7,
                    pc: 0,
                },
                ObjectOp::Return { src: 0, pc: 2 },
            ]
        );
        let compiled = compile_object_method(&ops, 100, mock_abi()).expect("compile");
        let mut env = mock_env([0, 7, 0, 0, 0, 0, 0, 0], &[]);
        let p = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(p) }, 0);
        assert_eq!(env.returned, Some(1));
    }

    #[test]
    fn run_object_warms_up_then_compiles_and_dispatches() {
        let bytecode: Vec<u16> = vec![0x1052, 0x0003, 0x000f];
        let abi = mock_abi();
        let mut cache = JitCache::new();
        for _ in 0..(HOT_METHOD_THRESHOLD - 1) {
            assert!(cache.run_object(0, 500, &bytecode, 100, abi).is_none());
        }
        assert!(cache.run_object(0, 500, &bytecode, 100, abi).is_some());
    }

    #[test]
    fn object_decode_rejects_object_comparisons() {
        assert!(decode_object_subset(&[0x0038, 0x0002, 0x000f]).is_none());
        assert!(decode_object_subset(&[0x0132, 0x0002, 0x000f]).is_none());
        assert!(decode_object_subset(&[0x003a, 0x0002, 0x000f]).is_some());
    }

    #[test]
    fn run_object_sticky_rejects_unsupported() {
        let bytecode: Vec<u16> = vec![0x00f0, 0x000f];
        let abi = mock_abi();
        let mut cache = JitCache::new();
        for _ in 0..(HOT_METHOD_THRESHOLD + 3) {
            assert!(cache.run_object(0, 600, &bytecode, 100, abi).is_none());
        }
    }

    #[test]
    fn object_method_reads_a_field_and_computes() {
        let ops = vec![
            ObjectOp::IgetInt {
                dst: 0,
                obj: 1,
                field_index: 7,
                pc: 0,
            },
            ObjectOp::BinOp {
                dst: 0,
                a: 0,
                b: 0,
                kind: JitBinOp::Add,
            },
            ObjectOp::Const {
                dst: 2,
                literal: 100,
            },
            ObjectOp::BinOp {
                dst: 0,
                a: 0,
                b: 2,
                kind: JitBinOp::Add,
            },
            ObjectOp::Return { src: 0, pc: 0 },
        ];
        let abi = mock_abi();
        let compiled = compile_object_method(&ops, 100, abi).expect("should compile");
        let mut env = mock_env([0; 8], &[(7, 21)]);
        let env_ptr = &mut env as *mut MockEnv as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(env_ptr) }, 0);
        assert_eq!(env.returned, Some(142));
        assert_eq!(env.regs[0], 142);
    }

    // cite: art jit_code_cache.cc#AddMethod
    // cite: art interpreter_switch_impl-inl.h#IF_EQZ, IF_EQ
    #[test]
    fn shared_compiler_direct_frame_handles_null_object_branches_and_fast_returns() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");
        let ops = vec![
            ObjectOp::IfZero {
                a: 1,
                cmp: JitCmp::Eq,
                target: 3,
                pc: 0,
            },
            ObjectOp::Const { dst: 0, literal: 7 },
            ObjectOp::Return { src: 0, pc: 4 },
            ObjectOp::Const {
                dst: 0,
                literal: 42,
            },
            ObjectOp::Return { src: 0, pc: 8 },
        ];
        let (compiled, min_regs, _, _) = compiler.compile(&ops, 1, &[]).expect("compile");
        assert!(min_regs >= 2);

        let heap = JitHeapView::default();
        let mut env = mock_env([0; 8], &[]);
        let mut tags = [REG_TAG_INT as u8, REG_TAG_NULL as u8];
        let mut words = [0u64, 0u64];
        let status = unsafe {
            compiled.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(tags[0], REG_TAG_INT as u8);
        assert_eq!(words[0] as u32 as i32, 42);

        tags[1] = REG_TAG_OBJECT as u8;
        words[1] = 99;
        let status = unsafe {
            compiled.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 7);
    }

    #[test]
    fn compiled_code_calls_a_runtime_trampoline() {
        let compiled = compile_trampoline_call(add_ctx_counter).expect("should compile");
        let mut counter: i32 = 10;
        let ctx = &mut counter as *mut i32 as *mut std::ffi::c_void;
        assert_eq!(unsafe { compiled.call(ctx, 5) }, 16);
        assert_eq!(unsafe { compiled.call(ctx, 5) }, 17);
        assert_eq!(counter, 12);
    }

    #[test]
    fn decode_rejects_div_and_rem() {
        assert!(decode_integer_subset(&[0x0093, 0x0100, 0x000f]).is_none());
        assert!(decode_integer_subset(&[0x00b3, 0x000f]).is_none());
    }

    #[test]
    fn decodes_2addr_lit_and_unary_opcodes() {
        let bytecode: Vec<u16> = vec![0x10b0, 0x00d8, 0x0700, 0x007b, 0x000f];
        let ops = decode_integer_subset(&bytecode).expect("should decode");
        assert_eq!(
            ops,
            vec![
                JitOp::BinOp {
                    dst: 0,
                    a: 0,
                    b: 1,
                    kind: JitBinOp::Add,
                },
                JitOp::BinOpLit {
                    dst: 0,
                    src: 0,
                    literal: 7,
                    kind: JitLitOp::Add,
                },
                JitOp::UnOp {
                    dst: 0,
                    src: 0,
                    kind: JitUnOp::Neg,
                },
                JitOp::Return { src: 0 },
            ]
        );
        let compiled = compile(&ops, 2).expect("should compile");
        assert_eq!(compiled.call(&[3, 4]), -14);
    }

    // cite: art interpreter_switch_impl-inl.h#CMP_LONG, DIV_INT, REM_INT
    #[test]
    fn shared_compiler_handles_cmp_long_move_wide_and_checked_div_rem() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");

        let cmp_ops = vec![
            ObjectOp::MoveWide {
                dst: 0,
                src: 2,
                pc: 0,
            },
            ObjectOp::CmpLong {
                dst: 6,
                a: 0,
                b: 4,
                pc: 1,
            },
            ObjectOp::Return { src: 6, pc: 2 },
        ];
        let (cmp_fn, _, _, _) = compiler.compile(&cmp_ops, 2, &[]).expect("compile cmp");
        let heap = JitHeapView::default();
        let mut env = mock_env([0; 8], &[]);
        for (lhs, rhs, expected) in [(10i64, 20i64, -1i32), (20, 20, 0), (30, 20, 1)] {
            let mut tags = [
                REG_TAG_INT as u8,
                REG_TAG_INT as u8,
                REG_TAG_LONG as u8,
                REG_TAG_LONG as u8,
                REG_TAG_LONG as u8,
                REG_TAG_LONG as u8,
                REG_TAG_INT as u8,
            ];
            let mut words = [0, 0, lhs as u64, lhs as u64, rhs as u64, rhs as u64, 0];
            let status = unsafe {
                cmp_fn.call_direct(
                    &mut env as *mut MockEnv as *mut std::ffi::c_void,
                    tags.as_mut_ptr(),
                    words.as_mut_ptr(),
                    &heap,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 6);
            assert_eq!(words[6] as u32 as i32, expected);
        }

        let div_ops = vec![
            ObjectOp::IntDivRem {
                dst: 0,
                a: 1,
                b: 2,
                is_rem: false,
                pc: 7,
            },
            ObjectOp::Return { src: 0, pc: 8 },
        ];
        let (div_fn, _, _, _) = compiler.compile(&div_ops, 1, &[]).expect("compile div");
        let mut tags = [REG_TAG_INT as u8; 3];
        let mut words = [0u64, i32::MIN as u32 as u64, (-1i32) as u32 as u64];
        let status = unsafe {
            div_fn.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, i32::MIN);

        words = [0u64, 10, 0];
        let status = unsafe {
            div_fn.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, 1);
        assert_eq!(env.handoff, Some(7));
    }

    // cite: art interpreter_switch_impl-inl.h#ARRAY_LENGTH, AGET, AGET_WIDE, APUT
    // cite: art nterp.cc#NterpGetInstanceFieldOffset
    #[test]
    fn shared_compiler_inline_heap_reads_and_writes_arrays_and_fields() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");

        let array_ops = vec![
            ObjectOp::ArrayLength {
                dst: 0,
                array: 4,
                pc: 0,
            },
            ObjectOp::ArrayGet {
                dst: 1,
                array: 4,
                index: 5,
                pc: 1,
            },
            ObjectOp::BinOp {
                dst: 2,
                a: 0,
                b: 1,
                kind: JitBinOp::Add,
            },
            ObjectOp::ArraySet {
                array: 4,
                index: 5,
                src: 2,
                pc: 2,
            },
            ObjectOp::ArrayGetWide {
                dst: 6,
                array: 8,
                index: 5,
                pc: 3,
            },
            ObjectOp::Return { src: 2, pc: 4 },
        ];
        let (arr_fn, _, field_sites, _) = compiler
            .compile(&array_ops, 4, &[])
            .expect("compile array ops");
        assert_eq!(field_sites, 0);

        let mut int_data = [10i32, 20, 30, 40];
        let mut long_data = [100i64, 200, 300];
        let arrays = [
            JitArrayHeader::default(),
            JitArrayHeader {
                data: int_data.as_mut_ptr() as *mut u8,
                tags: std::ptr::null_mut(),
                len: int_data.len() as u32,
                kind: ARRAY_KIND_INT,
            },
            JitArrayHeader {
                data: long_data.as_mut_ptr() as *mut u8,
                tags: std::ptr::null_mut(),
                len: long_data.len() as u32,
                kind: ARRAY_KIND_LONG,
            },
        ];
        let heap = JitHeapView {
            objects_ptr: std::ptr::null(),
            objects_len: 0,
            arrays_ptr: arrays.as_ptr(),
            arrays_len: arrays.len(),
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [
            0u8,
            0,
            0,
            0,
            REG_TAG_OBJECT as u8,
            REG_TAG_INT as u8,
            0,
            0,
            REG_TAG_OBJECT as u8,
        ];
        let mut words = [0u64, 0, 0, 0, 1, 2, 0, 0, 2];
        let status = unsafe {
            arr_fn.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 2);
        assert_eq!(words[2] as u32 as i32, 34);
        assert_eq!(int_data[2], 34);
        assert_eq!(tags[6], REG_TAG_LONG as u8);
        assert_eq!(words[6] as i64, 300);
        assert_eq!(test_env.invoked, 1);

        let field_ops = vec![
            ObjectOp::IgetInt {
                dst: 0,
                obj: 4,
                field_index: 10,
                pc: 0,
            },
            ObjectOp::BinOpLit {
                dst: 1,
                src: 0,
                literal: 5,
                kind: JitLitOp::Add,
                pc: 1,
            },
            ObjectOp::IputField {
                val: 1,
                obj: 4,
                field_index: 10,
                pc: 1,
            },
            ObjectOp::IgetLong {
                dst: 2,
                obj: 4,
                field_index: 11,
                pc: 2,
            },
            ObjectOp::Return { src: 2, pc: 3 },
        ];
        let (fld_fn, _, field_sites, _) = compiler
            .compile(&field_ops, 4, &[])
            .expect("compile field ops");
        assert_eq!(field_sites, 3);

        let mut obj_tags = [REG_TAG_INT as u8, REG_TAG_LONG as u8];
        let mut obj_words = [100u64, 9_000_000_000u64];
        let objects = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: obj_tags.as_mut_ptr(),
                words: obj_words.as_mut_ptr(),
                layout: 7,
                len: 2,
            },
        ];
        let field_caches = [
            JitFieldCacheSlot::mono(7, 0),
            JitFieldCacheSlot::mono(7, 0),
            JitFieldCacheSlot::mono(7, 1),
        ];
        let heap = JitHeapView {
            objects_ptr: objects.as_ptr(),
            objects_len: objects.len(),
            arrays_ptr: std::ptr::null(),
            arrays_len: 0,
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        test_env.invoked = 0;
        let mut tags = [0u8, 0, 0, 0, REG_TAG_OBJECT as u8];
        let mut words = [0u64, 0, 0, 0, 1];
        let status = unsafe {
            fld_fn.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 2);
        assert_eq!(obj_words[0] as u32 as i32, 105);
        assert_eq!(tags[2], REG_TAG_LONG as u8);
        assert_eq!(words[2], 9_000_000_000u64);
        assert_eq!(test_env.invoked, 1);
    }

    // cite: art interpreter_switch_impl-inl.h#MOVE_OBJECT, IGET_OBJECT, IPUT_OBJECT, AGET_OBJECT, APUT_OBJECT, CHECK_CAST
    #[test]
    fn shared_compiler_inline_object_ops_execute_without_ffi() {
        extern "C" fn panic_move(_env: *mut std::ffi::c_void, _dst: u32, _src: u32) {
            panic!("inline Move(Object) should not hit FFI");
        }
        extern "C" fn panic_iget_object(
            _env: *mut std::ffi::c_void,
            _dst: u32,
            _obj: u32,
            _field_index: u32,
            _pc: u32,
            _site: u32,
        ) -> i32 {
            panic!("inline IgetObject should not hit FFI");
        }
        extern "C" fn panic_iput_field(
            _env: *mut std::ffi::c_void,
            _val: u32,
            _obj: u32,
            _field_index: u32,
            _pc: u32,
            _site: u32,
        ) -> i32 {
            panic!("inline IputField(Object) should not hit FFI");
        }
        extern "C" fn panic_aget(
            _env: *mut std::ffi::c_void,
            _dst: u32,
            _array: u32,
            _index: u32,
            _pc: u32,
        ) -> i32 {
            panic!("inline ArrayGet(Object) should not hit FFI");
        }
        extern "C" fn panic_aput(
            _env: *mut std::ffi::c_void,
            _array: u32,
            _index: u32,
            _src: u32,
            _pc: u32,
        ) -> i32 {
            panic!("inline ArraySet(Object) should not hit FFI");
        }
        extern "C" fn panic_check_cast(
            _env: *mut std::ffi::c_void,
            _reg: u32,
            _type_index: u32,
            _pc: u32,
            _site: u32,
        ) -> i32 {
            panic!("inline CheckCast should not hit FFI");
        }

        let mut abi = mock_abi();
        abi.move_reg = panic_move;
        abi.iget_object = panic_iget_object;
        abi.iput_field = panic_iput_field;
        abi.aget = panic_aget;
        abi.aput = panic_aput;
        abi.check_cast = panic_check_cast;

        let mut compiler = SharedObjectCompiler::new(abi).expect("shared compiler");
        let ops = vec![
            ObjectOp::IgetObject {
                dst: 0,
                obj: 4,
                field_index: 10,
                pc: 0,
            },
            ObjectOp::CheckCast {
                reg: 0,
                type_index: 3,
                pc: 1,
            },
            ObjectOp::Move { dst: 1, src: 0 },
            ObjectOp::IputField {
                val: 1,
                obj: 4,
                field_index: 11,
                pc: 2,
            },
            ObjectOp::ArraySet {
                array: 5,
                index: 6,
                src: 1,
                pc: 3,
            },
            ObjectOp::ArrayGet {
                dst: 2,
                array: 5,
                index: 6,
                pc: 4,
            },
            ObjectOp::ReturnObject { src: 2 },
        ];
        let (func, _, field_sites, _) = compiler.compile(&ops, 4, &[]).expect("compile object ops");
        assert_eq!(field_sites, 3);

        let mut obj1_tags = [REG_TAG_OBJECT as u8, REG_TAG_NULL as u8];
        let mut obj1_words = [2u64, 0u64];
        let objects = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: obj1_tags.as_mut_ptr(),
                words: obj1_words.as_mut_ptr(),
                layout: 7,
                len: 2,
            },
            JitObjectHeader {
                tags: std::ptr::null_mut(),
                words: std::ptr::null_mut(),
                layout: 9,
                len: 0,
            },
        ];
        let mut arr_tags = [REG_TAG_NULL as u8; 4];
        let mut arr_words = [0u64; 4];
        let arrays = [
            JitArrayHeader::default(),
            JitArrayHeader {
                data: arr_words.as_mut_ptr() as *mut u8,
                tags: arr_tags.as_mut_ptr(),
                len: 4,
                kind: ARRAY_KIND_OBJECT,
            },
        ];
        let field_caches = [
            JitFieldCacheSlot::mono(7, 0),
            JitFieldCacheSlot::mono(9, 0),
            JitFieldCacheSlot::mono(7, 1),
        ];
        let heap = JitHeapView {
            objects_ptr: objects.as_ptr(),
            objects_len: objects.len(),
            arrays_ptr: arrays.as_ptr(),
            arrays_len: arrays.len(),
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [
            0u8,
            0,
            0,
            0,
            REG_TAG_OBJECT as u8,
            REG_TAG_OBJECT as u8,
            REG_TAG_INT as u8,
        ];
        let mut words = [0u64, 0, 0, 0, 1, 1, 2];
        let status = unsafe {
            func.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_OBJ_TAG << 16) | 2);
        assert_eq!(tags[1], REG_TAG_OBJECT as u8);
        assert_eq!(words[1], 2);
        assert_eq!(obj1_tags[1], REG_TAG_OBJECT as u8);
        assert_eq!(obj1_words[1], 2);
        assert_eq!(arr_tags[2], REG_TAG_OBJECT as u8);
        assert_eq!(arr_words[2], 2);
        assert_eq!(tags[2], REG_TAG_OBJECT as u8);
        assert_eq!(words[2], 2);
        assert_eq!(test_env.invoked, 1);
    }

    // cite: art quick_trampoline_entrypoints.cc#artQuickResolutionTrampoline
    #[test]
    fn shared_compiler_direct_jit_to_jit_calls_execute_without_ffi() {
        extern "C" fn panic_invoke(_env: *mut std::ffi::c_void, _site: u32, _res: u32) -> i32 {
            panic!("direct JIT-to-JIT call should not hit rt_invoke FFI");
        }
        let mut abi = mock_abi();
        abi.invoke = panic_invoke;
        let mut compiler = SharedObjectCompiler::new(abi).expect("shared compiler");

        let getter_ops = vec![
            ObjectOp::IgetInt {
                dst: 0,
                obj: 1,
                field_index: 10,
                pc: 0,
            },
            ObjectOp::BinOpLit {
                dst: 0,
                src: 0,
                literal: 7,
                kind: JitLitOp::Add,
                pc: 1,
            },
            ObjectOp::Return { src: 0, pc: 2 },
        ];
        let (getter_fn, _, getter_fs, getter_ds) = compiler
            .compile(&getter_ops, 1, &[])
            .expect("compile getter");
        assert_eq!(getter_fs, 1);
        assert_eq!(getter_ds, 1);

        let setter_ops = vec![
            ObjectOp::IputField {
                val: 1,
                obj: 0,
                field_index: 10,
                pc: 0,
            },
            ObjectOp::ReturnVoid,
        ];
        let (setter_fn, _, setter_fs, setter_ds) = compiler
            .compile(&setter_ops, 0, &[])
            .expect("compile setter");
        assert_eq!(setter_fs, 1);
        assert_eq!(setter_ds, 1);

        let caller_invokes = vec![
            CompiledInvoke {
                pc: 0,
                kind: crate::dex_interpreter::DexInvokeKind::Virtual,
                range: false,
                method_index: 1,
                argument_registers: smallvec::smallvec![2],
                declaring_class_descriptor: None,
                can_direct_call: true,
            },
            CompiledInvoke {
                pc: 2,
                kind: crate::dex_interpreter::DexInvokeKind::Virtual,
                range: false,
                method_index: 2,
                argument_registers: smallvec::smallvec![2, 0],
                declaring_class_descriptor: None,
                can_direct_call: true,
            },
        ];
        let caller_ops = vec![
            ObjectOp::Invoke { pc: 0 },
            ObjectOp::MoveResult {
                dst: 0,
                wide: false,
                pc: 1,
            },
            ObjectOp::Invoke { pc: 2 },
            ObjectOp::Return { src: 0, pc: 3 },
        ];
        let (caller_fn, _, _, _) = compiler
            .compile(&caller_ops, 2, &caller_invokes)
            .expect("compile caller");

        let mut obj_tags = [REG_TAG_INT as u8];
        let mut obj_words = [35u64];
        let objects = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: obj_tags.as_mut_ptr(),
                words: obj_words.as_mut_ptr(),
                layout: 4,
                len: 1,
            },
        ];
        let heap = JitHeapView {
            objects_ptr: objects.as_ptr(),
            objects_len: objects.len(),
            arrays_ptr: std::ptr::null(),
            arrays_len: 0,
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        let getter_fc = [JitFieldCacheSlot::mono(4, 0)];
        let setter_fc = [JitFieldCacheSlot::mono(4, 0)];
        let caller_ic = [
            JitInvokeCacheSlot {
                entries: [
                    JitInvokeCacheTarget {
                        expected_layout: 4,
                        register_count: 2,
                        first_param_reg: 1,
                        direct_safe: getter_ds,
                        _pad: [0; 7],
                        entry: getter_fn.entry_ptr(),
                        callee_field_caches: getter_fc.as_ptr(),
                        callee_invoke_caches: std::ptr::null(),
                        target: std::ptr::null(),
                    },
                    JitInvokeCacheTarget::empty(),
                ],
                ..JitInvokeCacheSlot::with_site(0, true, &[2])
            },
            JitInvokeCacheSlot {
                entries: [
                    JitInvokeCacheTarget {
                        expected_layout: 4,
                        register_count: 2,
                        first_param_reg: 0,
                        direct_safe: setter_ds,
                        _pad: [0; 7],
                        entry: setter_fn.entry_ptr(),
                        callee_field_caches: setter_fc.as_ptr(),
                        callee_invoke_caches: std::ptr::null(),
                        target: std::ptr::null(),
                    },
                    JitInvokeCacheTarget::empty(),
                ],
                ..JitInvokeCacheSlot::with_site(2, true, &[2, 0])
            },
        ];
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [0u8, 0, REG_TAG_OBJECT as u8];
        let mut words = [0u64, 0, 1];
        let status = unsafe {
            caller_fn.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                caller_ic.as_ptr(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 42);
        assert_eq!(obj_words[0] as u32 as i32, 42);
        assert_eq!(test_env.invoked, 1);
    }

    // cite: art interpreter_switch_impl-inl.h#INSTANCE_OF
    #[test]
    fn shared_compiler_inlines_instance_of_without_ffi() {
        extern "C" fn panic_instance_of(
            _env: *mut std::ffi::c_void,
            _dst: u32,
            _reg: u32,
            _type_index: u32,
            _pc: u32,
            _site: u32,
        ) -> i32 {
            panic!("inline InstanceOf should not hit FFI");
        }
        let mut abi = mock_abi();
        abi.instance_of = panic_instance_of;
        let mut compiler = SharedObjectCompiler::new(abi).expect("shared compiler");
        let ops = vec![
            ObjectOp::InstanceOf {
                dst: 0,
                reg: 1,
                type_index: 5,
                pc: 0,
            },
            ObjectOp::Return { src: 0, pc: 1 },
        ];
        let (func, _, field_sites, direct_safe) =
            compiler.compile(&ops, 1, &[]).expect("compile instanceof");
        assert_eq!(field_sites, 1);
        assert_eq!(direct_safe, 1);

        let objects = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: std::ptr::null_mut(),
                words: std::ptr::null_mut(),
                layout: 12,
                len: 0,
            },
        ];
        let heap = JitHeapView {
            objects_ptr: objects.as_ptr(),
            objects_len: objects.len(),
            arrays_ptr: std::ptr::null(),
            arrays_len: 0,
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        let field_caches = [JitFieldCacheSlot::mono(12, 1)];
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [0u8, REG_TAG_OBJECT as u8];
        let mut words = [0u64, 1];
        let status = unsafe {
            func.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 1);

        let mut null_tags = [0u8, REG_TAG_NULL as u8];
        let mut null_words = [0u64, 0];
        let status = unsafe {
            func.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                null_tags.as_mut_ptr(),
                null_words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(null_words[0] as u32 as i32, 0);
    }

    // cite: art oat_writer.cc#OatWriter::WriteOatDexFiles
    // cite: art oat_file.cc#OatFileBase::Setup
    #[test]
    fn aot_native_cache_roundtrip_loads_and_executes() {
        let dir = std::env::temp_dir().join(format!(
            "aesopfenestra_aot_roundtrip_{}",
            std::process::id()
        ));
        let path = dir.join("test_native.wart");
        let _ = std::fs::remove_file(&path);
        let checksum = 0x1234_5678_9abc_def0u64;
        let abi = mock_abi();
        let ops = vec![
            ObjectOp::BinOpLit {
                dst: 0,
                src: 1,
                literal: 19,
                kind: JitLitOp::Add,
                pc: 0,
            },
            ObjectOp::Return { src: 0, pc: 1 },
        ];
        let mut writer = JitCache::new();
        writer.enable_aot_recording();
        let _ = writer
            .compile_object_now(0, 0x40, &[], 1, abi, || {
                Some((
                    ops.clone(),
                    CompiledMeta::new(HashMap::new(), Vec::new(), 2),
                ))
            })
            .expect("sync compile");
        writer.save_aot_cache(&path, checksum, abi);
        assert!(path.exists());

        let mut reader = JitCache::new();
        assert_eq!(reader.load_aot_cache(&path, checksum, abi), 1);
        let (func, meta) = reader.preloaded_object(0, 0x40).expect("preloaded fn");
        assert_eq!(meta.direct_safe, 1);
        let heap = JitHeapView::default();
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [0u8, REG_TAG_INT as u8];
        let mut words = [0u64, 23];
        let status = unsafe {
            func.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 42);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // cite: art thread_pool.cc#ThreadPoolWorker::Run
    #[test]
    fn background_compiler_compiles_and_drains_asynchronously() {
        let abi = mock_abi();
        let ops = vec![
            ObjectOp::BinOpLit {
                dst: 0,
                src: 1,
                literal: 100,
                kind: JitLitOp::Add,
                pc: 0,
            },
            ObjectOp::Return { src: 0, pc: 1 },
        ];
        let mut cache = JitCache::new();
        assert!(cache.submit_object_async(0, 0x80, &[], 1, || {
            Some((
                ops.clone(),
                CompiledMeta::new(HashMap::new(), Vec::new(), 2),
            ))
        }));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !cache.has_ready() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let drained = cache.drain_ready(abi);
        assert_eq!(drained.len(), 1);
        let (key, compiled) = &drained[0];
        assert_eq!(*key, (0, 0x80));
        let (func, _meta) = compiled.as_ref().expect("background compile result");
        let heap = JitHeapView::default();
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [0u8, REG_TAG_INT as u8];
        let mut words = [0u64, 7];
        let status = unsafe {
            func.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 107);
    }

    // cite: art nterp.cc#NterpGetStaticField
    #[test]
    fn shared_compiler_inlines_sget_and_allows_bail_in_direct_safe() {
        extern "C" fn panic_sget(
            _env: *mut std::ffi::c_void,
            _dst: u32,
            _field_index: u32,
            _pc: u32,
            _site: u32,
        ) -> i32 {
            panic!("inline Sget should not hit FFI");
        }
        let mut abi = mock_abi();
        abi.sget_int = panic_sget;
        abi.sget_object = panic_sget;
        let mut compiler = SharedObjectCompiler::new(abi).expect("shared compiler");
        let ops = vec![
            ObjectOp::SgetObject {
                dst: 0,
                field_index: 1,
                pc: 0,
            },
            ObjectOp::IfZero {
                a: 0,
                cmp: JitCmp::Eq,
                target: 4,
                pc: 1,
            },
            ObjectOp::SgetInt {
                dst: 1,
                field_index: 2,
                pc: 2,
            },
            ObjectOp::Return { src: 1, pc: 3 },
            ObjectOp::Bail { pc: 4 },
        ];
        let (func, _, field_sites, direct_safe) =
            compiler.compile(&ops, 2, &[]).expect("compile sget");
        assert_eq!(field_sites, 2);
        assert_eq!(direct_safe, 1);
        let field_caches = [
            JitFieldCacheSlot::mono(REG_TAG_OBJECT as u32, 77),
            JitFieldCacheSlot::mono(REG_TAG_INT as u32, 42),
        ];
        let heap = JitHeapView::default();
        #[repr(C)]
        struct TestEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut test_env = TestEnv {
            invoked: 0,
            is_direct: 1,
            direct_depth: 1,
            _pad: 0,
        };
        let mut tags = [0u8, 0];
        let mut words = [0u64, 0];
        let status = unsafe {
            func.call_direct(
                &mut test_env as *mut TestEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 1);
        assert_eq!(words[1] as u32 as i32, 42);
    }

    // cite: art dex_instruction_list.h#PACKED_SWITCH, SPARSE_SWITCH
    #[test]
    fn shared_compiler_switch_dispatches_signed_keys_and_default() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");
        let ops = vec![
            ObjectOp::Switch {
                reg: 1,
                cases: vec![(-1, 1), (0, 3), (42, 5)],
                default_target: 7,
                pc: 0,
            },
            ObjectOp::Const {
                dst: 0,
                literal: 100,
            },
            ObjectOp::Return { src: 0, pc: 1 },
            ObjectOp::Const {
                dst: 0,
                literal: 200,
            },
            ObjectOp::Return { src: 0, pc: 2 },
            ObjectOp::Const {
                dst: 0,
                literal: 300,
            },
            ObjectOp::Return { src: 0, pc: 3 },
            ObjectOp::Const {
                dst: 0,
                literal: 999,
            },
            ObjectOp::Return { src: 0, pc: 4 },
        ];
        let (func, _, _, _) = compiler.compile(&ops, 1, &[]).expect("compile switch");
        let heap = JitHeapView::default();
        let mut dummy_env = 0u64;
        for (input, expected) in [
            (-1i32, 100u64),
            (0, 200),
            (42, 300),
            (7, 999),
            (i32::MIN, 999),
        ] {
            let mut tags = [0u8, REG_TAG_INT as u8];
            let mut words = [0u64, u64::from(input as u32)];
            let status = unsafe {
                func.call_direct(
                    &mut dummy_env as *mut u64 as *mut std::ffi::c_void,
                    tags.as_mut_ptr(),
                    words.as_mut_ptr(),
                    &heap,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
            assert_eq!(words[0], expected);
        }
    }

    // cite: art quick_trampoline_entrypoints.cc#artQuickToInterpreterBridge
    #[test]
    fn shared_compiler_direct_call_resumes_from_bail_pc_after_field_write() {
        #[repr(C)]
        struct DirectEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
            resume_pc: u32,
            caller_env: *mut std::ffi::c_void,
            callee_target: *const std::ffi::c_void,
            callee_tags: *mut u8,
            callee_words: *mut u64,
        }
        extern "C" fn panic_invoke(_env: *mut std::ffi::c_void, _site: u32, _res: u32) -> i32 {
            panic!("direct call that bails after write must not retry via rt_invoke");
        }
        extern "C" fn record_bail(env: *mut std::ffi::c_void, pc: u32) -> i32 {
            let direct = unsafe { &mut *(env as *mut DirectEnv) };
            assert_eq!(direct.is_direct, 1);
            direct.resume_pc = pc;
            1
        }
        extern "C" fn finish_from_bail(env: *mut std::ffi::c_void, exit_status: i32) -> i32 {
            let direct = unsafe { &mut *(env as *mut DirectEnv) };
            assert_eq!(exit_status, 1);
            assert_eq!(direct.invoked, 1);
            assert_eq!(direct.resume_pc, 7);
            unsafe {
                let flushed = (*direct.callee_words.add(1)) as u32 as i32;
                *direct.callee_tags = REG_TAG_INT as u8;
                *direct.callee_words = u64::from((flushed + 100) as u32);
            }
            JIT_STATUS_RETURN_PRIM_TAG << 16
        }
        let mut abi = mock_abi();
        abi.invoke = panic_invoke;
        abi.bail = record_bail;
        abi.direct_finish = finish_from_bail;
        let mut compiler = SharedObjectCompiler::new(abi).expect("shared compiler");

        let callee_ops = vec![
            ObjectOp::Const {
                dst: 1,
                literal: 55,
            },
            ObjectOp::IputField {
                val: 1,
                obj: 0,
                field_index: 10,
                pc: 2,
            },
            ObjectOp::Bail { pc: 7 },
        ];
        let (callee_fn, _, _, callee_ds) = compiler
            .compile(&callee_ops, 0, &[])
            .expect("compile callee");
        assert_eq!(callee_ds, 1);

        let caller_invokes = vec![CompiledInvoke {
            pc: 0,
            kind: crate::dex_interpreter::DexInvokeKind::Virtual,
            range: false,
            method_index: 1,
            argument_registers: smallvec::smallvec![1],
            declaring_class_descriptor: None,
            can_direct_call: true,
        }];
        let caller_ops = vec![
            ObjectOp::Invoke { pc: 0 },
            ObjectOp::MoveResult {
                dst: 0,
                wide: false,
                pc: 3,
            },
            ObjectOp::Return { src: 0, pc: 4 },
        ];
        let (caller_fn, _, _, _) = compiler
            .compile(&caller_ops, 1, &caller_invokes)
            .expect("compile caller");

        let mut obj_tags = [REG_TAG_INT as u8];
        let mut obj_words = [0u64];
        let objects = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: obj_tags.as_mut_ptr(),
                words: obj_words.as_mut_ptr(),
                layout: 4,
                len: 1,
            },
        ];
        let heap = JitHeapView {
            objects_ptr: objects.as_ptr(),
            objects_len: objects.len(),
            arrays_ptr: std::ptr::null(),
            arrays_len: 0,
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        let callee_fc = [JitFieldCacheSlot::mono(4, 0)];
        let caller_ic = [JitInvokeCacheSlot {
            entries: [
                JitInvokeCacheTarget {
                    expected_layout: 4,
                    register_count: 2,
                    first_param_reg: 0,
                    direct_safe: callee_ds,
                    _pad: [0; 7],
                    entry: callee_fn.entry_ptr(),
                    callee_field_caches: callee_fc.as_ptr(),
                    callee_invoke_caches: std::ptr::null(),
                    target: std::ptr::null(),
                },
                JitInvokeCacheTarget::empty(),
            ],
            ..JitInvokeCacheSlot::with_site(0, true, &[1])
        }];
        #[repr(C)]
        struct RootEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut root_env = RootEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [0u8, REG_TAG_OBJECT as u8];
        let mut words = [0u64, 1];
        let status = unsafe {
            caller_fn.call_direct(
                &mut root_env as *mut RootEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                caller_ic.as_ptr(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 155);
        assert_eq!(obj_words[0] as u32 as i32, 55);
        assert_eq!(root_env.invoked, 1);
    }

    // cite: art interpreter_switch_impl-inl.h#ADD_DOUBLE, REM_DOUBLE, NEG_DOUBLE, CMPL_DOUBLE, DIV_LONG, REM_LONG, REM_FLOAT, INT_TO_DOUBLE, DOUBLE_TO_INT, LONG_TO_FLOAT, FLOAT_TO_LONG
    #[test]
    fn direct_jit_executes_double_long_div_rem_and_converts() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");
        let ops = vec![
            ObjectOp::Convert {
                dst: 0,
                src: 4,
                kind: JitConvKind::IntToDouble,
                pc: 0,
            },
            ObjectOp::Convert {
                dst: 2,
                src: 5,
                kind: JitConvKind::IntToDouble,
                pc: 1,
            },
            ObjectOp::DoubleBinOp {
                dst: 0,
                a: 0,
                b: 2,
                kind: JitFloatOp::Div,
                pc: 2,
            },
            ObjectOp::DoubleNeg {
                dst: 0,
                src: 0,
                pc: 3,
            },
            ObjectOp::DoubleBinOp {
                dst: 0,
                a: 0,
                b: 2,
                kind: JitFloatOp::Rem,
                pc: 4,
            },
            ObjectOp::Convert {
                dst: 6,
                src: 0,
                kind: JitConvKind::DoubleToFloat,
                pc: 5,
            },
            ObjectOp::Convert {
                dst: 7,
                src: 5,
                kind: JitConvKind::IntToFloat,
                pc: 6,
            },
            ObjectOp::FloatBinOp {
                dst: 6,
                a: 6,
                b: 7,
                kind: JitFloatOp::Rem,
                pc: 7,
            },
            ObjectOp::Convert {
                dst: 0,
                src: 6,
                kind: JitConvKind::FloatToLong,
                pc: 8,
            },
            ObjectOp::LongConst { dst: 2, value: -1 },
            ObjectOp::LongDivRem {
                dst: 0,
                a: 0,
                b: 2,
                is_rem: false,
                pc: 9,
            },
            ObjectOp::Convert {
                dst: 2,
                src: 0,
                kind: JitConvKind::LongToDouble,
                pc: 10,
            },
            ObjectOp::CmpDouble {
                dst: 8,
                a: 2,
                b: 2,
                bias: JitFloatCmpBias::Less,
                pc: 11,
            },
            ObjectOp::Convert {
                dst: 9,
                src: 2,
                kind: JitConvKind::DoubleToInt,
                pc: 12,
            },
            ObjectOp::BinOp {
                dst: 8,
                a: 8,
                b: 9,
                kind: JitBinOp::Add,
            },
            ObjectOp::Return { src: 8, pc: 13 },
        ];
        let (func, _, _, _) = compiler.compile(&ops, 4, &[]).expect("compile");
        let mut tags = [0u8; 12];
        let mut words = [0u64; 12];
        tags[4] = REG_TAG_INT as u8;
        words[4] = 27u64;
        tags[5] = REG_TAG_INT as u8;
        words[5] = 4u64;
        let heap = JitHeapView::default();
        let mut env = mock_env([0; 8], &[]);
        let status = unsafe {
            func.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 8);
        assert_eq!(words[8] as u32 as i32, 2);
    }

    // cite: art interpreter_switch_impl-inl.h#DIV_LONG, REM_LONG
    #[test]
    fn direct_jit_long_div_rem_handles_min_overflow_and_sget_long_cache() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");
        let ops = vec![
            ObjectOp::SgetLong {
                dst: 0,
                field_index: 1,
                pc: 0,
            },
            ObjectOp::LongConst { dst: 2, value: -1 },
            ObjectOp::LongDivRem {
                dst: 4,
                a: 0,
                b: 2,
                is_rem: false,
                pc: 1,
            },
            ObjectOp::LongDivRem {
                dst: 6,
                a: 0,
                b: 2,
                is_rem: true,
                pc: 2,
            },
            ObjectOp::CmpLong {
                dst: 8,
                a: 4,
                b: 0,
                pc: 3,
            },
            ObjectOp::LongToInt {
                dst: 9,
                src: 6,
                pc: 4,
            },
            ObjectOp::BinOp {
                dst: 8,
                a: 8,
                b: 9,
                kind: JitBinOp::Add,
            },
            ObjectOp::Return { src: 8, pc: 5 },
        ];
        let (func, _, field_sites, _) = compiler.compile(&ops, 10, &[]).expect("compile");
        assert_eq!(field_sites, 1);
        let min_bits = i64::MIN as u64;
        let field_caches = [JitFieldCacheSlot {
            layout: REG_TAG_LONG as u32,
            slot: min_bits as u32,
            layout2: u32::MAX - 1,
            slot2: (min_bits >> 32) as u32,
        }];
        let mut tags = [0u8; 10];
        let mut words = [0u64; 10];
        let heap = JitHeapView::default();
        let mut env = mock_env([0; 8], &[]);
        let status = unsafe {
            func.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 8);
        assert_eq!(words[8] as u32 as i32, 0);
    }

    // cite: art profiling_info.h#InlineCache
    #[test]
    fn direct_jit_bimorphic_invoke_and_polymorphic_field_ic_hit_second_slot_natively() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");
        let callee_a_ops = vec![
            ObjectOp::IgetInt {
                dst: 0,
                obj: 1,
                field_index: 0,
                pc: 0,
            },
            ObjectOp::Return { src: 0, pc: 1 },
        ];
        let (callee_a_fn, _, _, callee_a_ds) = compiler
            .compile(&callee_a_ops, 1, &[])
            .expect("compile callee A");
        let callee_b_ops = vec![
            ObjectOp::IgetInt {
                dst: 0,
                obj: 1,
                field_index: 0,
                pc: 0,
            },
            ObjectOp::BinOpLit {
                dst: 0,
                src: 0,
                literal: 10,
                kind: JitLitOp::Add,
                pc: 1,
            },
            ObjectOp::Return { src: 0, pc: 2 },
        ];
        let (callee_b_fn, _, _, callee_b_ds) = compiler
            .compile(&callee_b_ops, 1, &[])
            .expect("compile callee B");
        let caller_ops = vec![
            ObjectOp::Invoke { pc: 0 },
            ObjectOp::MoveResultInt { dst: 0, pc: 3 },
            ObjectOp::Return { src: 0, pc: 4 },
        ];
        let invokes = vec![CompiledInvoke {
            pc: 0,
            kind: crate::dex_interpreter::DexInvokeKind::Virtual,
            method_index: 1,
            declaring_class_descriptor: None,
            argument_registers: [1].into_iter().collect(),
            range: false,
            can_direct_call: true,
        }];
        let (caller_fn, _, _, _) = compiler
            .compile(&caller_ops, 1, &invokes)
            .expect("compile caller");

        let mut obj0_tags = [REG_TAG_INT as u8, REG_TAG_INT as u8];
        let mut obj0_words = [11u64, 22u64];
        let mut obj1_tags = [REG_TAG_INT as u8, REG_TAG_INT as u8];
        let mut obj1_words = [33u64, 44u64];
        let objects = [
            JitObjectHeader {
                tags: obj0_tags.as_mut_ptr(),
                words: obj0_words.as_mut_ptr(),
                layout: 10,
                len: 2,
            },
            JitObjectHeader {
                tags: obj1_tags.as_mut_ptr(),
                words: obj1_words.as_mut_ptr(),
                layout: 20,
                len: 2,
            },
        ];
        let heap = JitHeapView {
            objects_ptr: objects.as_ptr(),
            objects_len: objects.len(),
            arrays_ptr: std::ptr::null(),
            arrays_len: 0,
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        let poly_fc = [JitFieldCacheSlot {
            layout: 10,
            slot: 0,
            layout2: 20,
            slot2: 1,
        }];
        let caller_ic = [JitInvokeCacheSlot {
            entries: [
                JitInvokeCacheTarget {
                    expected_layout: 10,
                    register_count: 2,
                    first_param_reg: 1,
                    direct_safe: callee_a_ds,
                    _pad: [0; 7],
                    entry: callee_a_fn.entry_ptr(),
                    callee_field_caches: poly_fc.as_ptr(),
                    callee_invoke_caches: std::ptr::null(),
                    target: std::ptr::null(),
                },
                JitInvokeCacheTarget {
                    expected_layout: 20,
                    register_count: 2,
                    first_param_reg: 1,
                    direct_safe: callee_b_ds,
                    _pad: [0; 7],
                    entry: callee_b_fn.entry_ptr(),
                    callee_field_caches: poly_fc.as_ptr(),
                    callee_invoke_caches: std::ptr::null(),
                    target: std::ptr::null(),
                },
            ],
            ..JitInvokeCacheSlot::with_site(0, true, &[1])
        }];
        #[repr(C)]
        struct RootEnv {
            invoked: u8,
            is_direct: u8,
            direct_depth: u8,
            _pad: u8,
        }
        let mut root_env = RootEnv {
            invoked: 0,
            is_direct: 0,
            direct_depth: 0,
            _pad: 0,
        };
        let mut tags = [0u8, REG_TAG_OBJECT as u8];
        let mut words = [0u64, 0u64];
        let status_a = unsafe {
            caller_fn.call_direct(
                &mut root_env as *mut RootEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                caller_ic.as_ptr(),
            )
        };
        assert_eq!(status_a, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 11);

        words[1] = 1;
        let status_b = unsafe {
            caller_fn.call_direct(
                &mut root_env as *mut RootEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                caller_ic.as_ptr(),
            )
        };
        assert_eq!(status_b, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 0);
        assert_eq!(words[0] as u32 as i32, 54);
    }

    // cite: art interpreter_switch_impl-inl.h#AGET, APUT, IF_EQ, IF_NE
    #[test]
    fn direct_jit_float_array_and_string_if_cmp_stay_in_jit_without_deopt() {
        let mut compiler = SharedObjectCompiler::new(mock_abi()).expect("shared compiler");
        let ops = vec![
            ObjectOp::ArraySet {
                array: 0,
                index: 1,
                src: 2,
                pc: 0,
            },
            ObjectOp::ArrayGetInt {
                dst: 3,
                array: 0,
                index: 1,
                pc: 2,
            },
            ObjectOp::IfCmp {
                a: 4,
                b: 5,
                cmp: JitCmp::Eq,
                target: 5,
                pc: 4,
            },
            ObjectOp::IfCmp {
                a: 4,
                b: 6,
                cmp: JitCmp::Ne,
                target: 5,
                pc: 6,
            },
            ObjectOp::Return { src: 3, pc: 8 },
            ObjectOp::Const { dst: 7, literal: 0 },
            ObjectOp::Return { src: 7, pc: 10 },
        ];
        let (func, _, _, _) = compiler.compile(&ops, 0, &[]).expect("compile");
        let mut arr_data = [0i32; 4];
        let arrays = [JitArrayHeader {
            data: arr_data.as_mut_ptr() as *mut u8,
            tags: std::ptr::null_mut(),
            len: 4,
            kind: ARRAY_KIND_INT,
        }];
        let heap = JitHeapView {
            objects_ptr: std::ptr::null(),
            objects_len: 0,
            arrays_ptr: arrays.as_ptr(),
            arrays_len: arrays.len(),
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        let mut env = mock_env([0, 0, 0, 0, 11, 22, 11, 0], &[]);
        let mut tags = [
            REG_TAG_OBJECT as u8,
            REG_TAG_INT as u8,
            REG_TAG_FLOAT as u8,
            0,
            REG_TAG_STRING as u8,
            REG_TAG_OBJECT as u8,
            REG_TAG_STRING as u8,
            0,
        ];
        let float_bits = 3.25_f32.to_bits();
        let mut words = [0u64, 2, u64::from(float_bits), 0, 0, 1, 0, 0];
        let status = unsafe {
            func.call_direct(
                &mut env as *mut MockEnv as *mut std::ffi::c_void,
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 3);
        assert_eq!(words[3] as u32, float_bits);
        assert_eq!(arr_data[2] as u32, float_bits);
    }

    #[test]
    fn measure_jit_vs_interpreter_on_an_integer_loop() {
        use std::time::Instant;

        struct NoopHandler;
        impl crate::dex_interpreter::DexInvocationHandler for NoopHandler {
            fn invoke(
                &mut self,
                _invocation: crate::dex_interpreter::DexInvocation,
            ) -> crate::error::Result<crate::dex_interpreter::DexInvocationResult> {
                unreachable!()
            }
        }

        let bytecode: Vec<u16> = vec![
            0x003d, 0x0007, 0x0190, 0x0001, 0x0091, 0x0200, 0xfa28, 0x010f,
        ];
        let n: i32 = 4000;
        let expected = crate::dex_interpreter::DexExecutionResult::Int(n * (n + 1) / 2);
        let code = crate::dex::DexCodeItem {
            registers_size: 3,
            ins_size: 3,
            outs_size: 0,
            tries_size: 0,
            debug_info_offset: 0,
            instructions: bytecode.clone(),
            try_blocks: Vec::new(),
        };
        let args = [
            crate::dex_interpreter::DexValue::Int(n),
            crate::dex_interpreter::DexValue::Int(0),
            crate::dex_interpreter::DexValue::Int(1),
        ];
        let mut handler = NoopHandler;
        let iterations = 200;
        let interp_start = Instant::now();
        for _ in 0..iterations {
            let result = crate::dex_interpreter::interpret_code_with_initial_arguments_in_context(
                &code,
                Some(&args),
                &mut handler,
                0,
            )
            .expect("interpret");
            assert_eq!(result, expected);
        }
        let interp = interp_start.elapsed();

        let ops = decode_integer_subset(&bytecode).expect("decode");
        let compiled = compile(&ops, 3).expect("compile");
        let registers = [n, 0, 1];
        assert_eq!(compiled.call(&registers), n * (n + 1) / 2);
        let jit_start = Instant::now();
        for _ in 0..iterations {
            assert_eq!(compiled.call(&registers), n * (n + 1) / 2);
        }
        let jit = jit_start.elapsed();

        let ratio = interp.as_secs_f64() / jit.as_secs_f64().max(1e-9);
        eprintln!(
            "[jit-measure] loop n={n} x{iterations}: interpreter={:?} jit={:?} speedup={ratio:.1}x",
            interp, jit
        );
    }

    // cite: libcore Float.java#floatToIntBits, isNaN, isInfinite
    // cite: libcore Double.java#doubleToLongBits, isNaN
    // cite: libcore Long.java#hashCode, compare, compareUnsigned, signum
    // cite: libcore Integer.java#compare, signum, highestOneBit, lowestOneBit
    // cite: libcore Boolean.java#hashCode
    // cite: libcore Math.java#abs, min, max, round, floor, ceil, sqrt
    // cite: libcore Enum.java#ordinal, compareTo
    #[test]
    fn direct_jit_executes_c1_math_bit_enum_and_null_assert_intrinsics() {
        use crate::vm_abi::{JitInvokeCacheSlot, JitInvokeCacheTarget, INVOKE_CACHE_NULL_ASSERT};
        let mut cache = JitCache::new();
        let abi = mock_abi();

        let ops = vec![
            ObjectOp::FloatToIntIntrinsic {
                dst: 1,
                src: 0,
                kind: JitFloatToIntIntrinsic::ToIntBits,
                pc: 0,
            },
            ObjectOp::FloatToIntIntrinsic {
                dst: 2,
                src: 0,
                kind: JitFloatToIntIntrinsic::IsNaN,
                pc: 1,
            },
            ObjectOp::FloatToIntIntrinsic {
                dst: 3,
                src: 4,
                kind: JitFloatToIntIntrinsic::IsInfinite,
                pc: 2,
            },
            ObjectOp::FloatUnOp {
                dst: 5,
                src: 6,
                kind: JitFloatUnOp::Abs,
                pc: 3,
            },
            ObjectOp::FloatBinOp {
                dst: 7,
                a: 8,
                b: 9,
                kind: JitFloatOp::Min,
                pc: 4,
            },
            ObjectOp::FloatBinOp {
                dst: 10,
                a: 8,
                b: 9,
                kind: JitFloatOp::Max,
                pc: 5,
            },
            ObjectOp::FloatToIntIntrinsic {
                dst: 11,
                src: 6,
                kind: JitFloatToIntIntrinsic::Round,
                pc: 6,
            },
            ObjectOp::IntIntrinsic1 {
                dst: 12,
                src: 13,
                kind: JitIntIntrinsic1::Signum,
                pc: 7,
            },
            ObjectOp::IntIntrinsic1 {
                dst: 14,
                src: 15,
                kind: JitIntIntrinsic1::HighestOneBit,
                pc: 8,
            },
            ObjectOp::IntIntrinsic1 {
                dst: 16,
                src: 15,
                kind: JitIntIntrinsic1::LowestOneBit,
                pc: 9,
            },
            ObjectOp::IntIntrinsic1 {
                dst: 17,
                src: 18,
                kind: JitIntIntrinsic1::BoolHashCode,
                pc: 10,
            },
            ObjectOp::IntIntrinsic2 {
                dst: 19,
                a: 13,
                b: 15,
                kind: JitIntIntrinsic2::Compare,
                pc: 11,
            },
            ObjectOp::LongToIntIntrinsic {
                dst: 22,
                src: 20,
                kind: JitLongToIntIntrinsic::HashCode,
                pc: 12,
            },
            ObjectOp::LongToIntIntrinsic {
                dst: 23,
                src: 20,
                kind: JitLongToIntIntrinsic::Signum,
                pc: 13,
            },
            ObjectOp::LongCmpIntrinsic {
                dst: 26,
                a: 20,
                b: 24,
                unsigned: false,
                pc: 14,
            },
            ObjectOp::LongCmpIntrinsic {
                dst: 27,
                a: 20,
                b: 24,
                unsigned: true,
                pc: 15,
            },
            ObjectOp::DoubleUnOp {
                dst: 28,
                src: 30,
                kind: JitDoubleUnOp::Sqrt,
                pc: 16,
            },
            ObjectOp::DoubleUnOp {
                dst: 32,
                src: 34,
                kind: JitDoubleUnOp::Floor,
                pc: 17,
            },
            ObjectOp::DoubleUnOp {
                dst: 36,
                src: 34,
                kind: JitDoubleUnOp::Ceil,
                pc: 18,
            },
            ObjectOp::LongToIntIntrinsic {
                dst: 38,
                src: 39,
                kind: JitLongToIntIntrinsic::DoubleIsNaN,
                pc: 19,
            },
            ObjectOp::EnumOrdinal {
                dst: 41,
                obj: 42,
                pc: 20,
            },
            ObjectOp::EnumCompareTo {
                dst: 43,
                a: 42,
                b: 44,
                pc: 21,
            },
            ObjectOp::Invoke { pc: 22 },
            ObjectOp::ReturnVoid,
        ];
        let invokes = vec![CompiledInvoke {
            pc: 22,
            method_index: 1,
            declaring_class_descriptor: None,
            kind: crate::dex_interpreter::DexInvokeKind::Static,
            range: false,
            argument_registers: smallvec::smallvec![42],
            can_direct_call: true,
        }];
        let meta = CompiledMeta::new(HashMap::new(), invokes, 48);
        let (compiled, _) = cache
            .compile_object_ops_now(0, 0x300, 0, abi, ops, meta)
            .expect("compile c1 ops");

        let mut tags = [REG_TAG_INT as u8; 48];
        let mut words = [0u64; 48];
        tags[0] = REG_TAG_FLOAT as u8;
        words[0] = 0x7fc0_0001u64;
        tags[4] = REG_TAG_FLOAT as u8;
        words[4] = f32::INFINITY.to_bits() as u64;
        tags[6] = REG_TAG_FLOAT as u8;
        words[6] = (-2.4f32).to_bits() as u64;
        tags[8] = REG_TAG_FLOAT as u8;
        words[8] = (-0.0f32).to_bits() as u64;
        tags[9] = REG_TAG_FLOAT as u8;
        words[9] = 0.0f32.to_bits() as u64;
        words[13] = (-42i32 as u32) as u64;
        words[15] = 0x0018_0020u64;
        words[18] = 1;
        tags[20] = REG_TAG_LONG as u8;
        tags[21] = REG_TAG_LONG as u8;
        words[20] = (-5i64) as u64;
        tags[24] = REG_TAG_LONG as u8;
        tags[25] = REG_TAG_LONG as u8;
        words[24] = 3u64;
        tags[30] = REG_TAG_LONG as u8;
        tags[31] = REG_TAG_LONG as u8;
        words[30] = 9.0f64.to_bits();
        tags[34] = REG_TAG_LONG as u8;
        tags[35] = REG_TAG_LONG as u8;
        words[34] = (-2.3f64).to_bits();
        tags[39] = REG_TAG_LONG as u8;
        tags[40] = REG_TAG_LONG as u8;
        words[39] = 0x7ff8_0000_0000_0005u64;
        tags[42] = REG_TAG_OBJECT as u8;
        words[42] = 1;
        tags[44] = REG_TAG_OBJECT as u8;
        words[44] = 2;

        let obj_hdrs = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: std::ptr::null_mut(),
                words: std::ptr::null_mut(),
                layout: 77,
                len: 0,
            },
            JitObjectHeader {
                tags: std::ptr::null_mut(),
                words: std::ptr::null_mut(),
                layout: 77,
                len: 0,
            },
        ];
        let enum_ordinals = [-1i32, 3, 1];
        let heap = JitHeapView {
            objects_ptr: obj_hdrs.as_ptr(),
            objects_len: obj_hdrs.len(),
            arrays_ptr: std::ptr::null(),
            arrays_len: 0,
            enum_ordinals_ptr: enum_ordinals.as_ptr(),
            enum_ordinals_len: enum_ordinals.len(),
        };
        let mut invoke_cache = JitInvokeCacheSlot::with_site(22, false, &[42]);
        invoke_cache.entries[0] = JitInvokeCacheTarget {
            expected_layout: INVOKE_CACHE_NULL_ASSERT,
            first_param_reg: 0,
            ..JitInvokeCacheTarget::empty()
        };
        let mut mock_env = mock_env([0; 8], &[]);
        let status = unsafe {
            compiled.call_direct(
                (&mut mock_env as *mut MockEnv).cast(),
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                std::ptr::null(),
                &invoke_cache,
            )
        };
        assert_eq!(status, JIT_STATUS_RETURN_VOID);
        assert!(mock_env.invoked_at.is_empty());
        assert_eq!(words[1] as u32, 0x7fc0_0000);
        assert_eq!(words[2] as i32, 1);
        assert_eq!(words[3] as i32, 1);
        assert_eq!(f32::from_bits(words[5] as u32), 2.4f32);
        assert_eq!(words[7] as u32, (-0.0f32).to_bits());
        assert_eq!(words[10] as u32, (0.0f32).to_bits());
        assert_eq!(words[11] as i32, -2);
        assert_eq!(words[12] as i32, -1);
        assert_eq!(words[14] as i32, 0x0010_0000);
        assert_eq!(words[16] as i32, 0x0000_0020);
        assert_eq!(words[17] as i32, 1231);
        assert_eq!(words[19] as i32, -1);
        let expected_lhash = ((-5i64) ^ (((-5i64) as u64 >> 32) as i64)) as i32;
        assert_eq!(words[22] as i32, expected_lhash);
        assert_eq!(words[23] as i32, -1);
        assert_eq!(words[26] as i32, -1);
        assert_eq!(words[27] as i32, 1);
        assert_eq!(f64::from_bits(words[28]), 3.0);
        assert_eq!(f64::from_bits(words[32]), -3.0);
        assert_eq!(f64::from_bits(words[36]), -2.0);
        assert_eq!(words[38] as i32, 1);
        assert_eq!(words[41] as i32, 3);
        assert_eq!(words[43] as i32, 2);
    }

    // cite: art intern_table.cc#InternStrong
    // cite: art interpreter_switch_impl-inl.h#IF_EQ, IF_NE, IGET_OBJECT, IPUT_OBJECT, AGET_OBJECT, APUT_OBJECT
    #[test]
    fn direct_jit_executes_unboxed_interned_string_and_reference_fast_paths() {
        extern "C" fn fail_move(_: *mut std::ffi::c_void, _: u32, _: u32) {
            panic!("move slow path should not run for interned strings");
        }
        extern "C" fn fail_iget(
            _: *mut std::ffi::c_void,
            _: u32,
            _: u32,
            _: u32,
            _: u32,
            _: u32,
        ) -> i32 {
            panic!("iget slow path should not run for interned strings");
        }
        extern "C" fn fail_iput(
            _: *mut std::ffi::c_void,
            _: u32,
            _: u32,
            _: u32,
            _: u32,
            _: u32,
        ) -> i32 {
            panic!("iput slow path should not run for interned strings");
        }
        extern "C" fn fail_aget(_: *mut std::ffi::c_void, _: u32, _: u32, _: u32, _: u32) -> i32 {
            panic!("aget slow path should not run for interned strings");
        }
        extern "C" fn fail_aput(_: *mut std::ffi::c_void, _: u32, _: u32, _: u32, _: u32) -> i32 {
            panic!("aput slow path should not run for interned strings");
        }
        extern "C" fn fail_sget(_: *mut std::ffi::c_void, _: u32, _: u32, _: u32, _: u32) -> i32 {
            panic!("sget slow path should not run for cached interned references");
        }
        extern "C" fn fail_eq(_: *mut std::ffi::c_void, _: u32, _: u32, _: u32) -> i32 {
            panic!("values_eq slow path should not run for interned strings/references");
        }
        extern "C" fn fail_take_ret(
            _: *mut std::ffi::c_void,
            _: *mut std::ffi::c_void,
            _: u32,
            _: u32,
            _: i32,
        ) -> i32 {
            panic!("take_direct_return slow path should not run for interned strings");
        }

        let mut cache = JitCache::new();
        let mut abi = mock_abi();
        abi.move_reg = fail_move;
        abi.iget_object = fail_iget;
        abi.iput_field = fail_iput;
        abi.aget = fail_aget;
        abi.aput = fail_aput;
        abi.sget_object = fail_sget;
        abi.values_eq = fail_eq;
        abi.take_direct_return = fail_take_ret;

        let callee_ops = vec![
            ObjectOp::Move { dst: 1, src: 0 },
            ObjectOp::ReturnObject { src: 1 },
        ];
        let (callee_fn, _) = cache
            .compile_object_ops_now(
                0,
                0x401,
                0,
                abi,
                callee_ops,
                CompiledMeta::new(HashMap::new(), Vec::new(), 2),
            )
            .expect("compile callee");

        let caller_ops = vec![
            ObjectOp::Move { dst: 1, src: 0 },
            ObjectOp::IputField {
                val: 1,
                obj: 2,
                field_index: 0,
                pc: 1,
            },
            ObjectOp::IgetObject {
                dst: 3,
                obj: 2,
                field_index: 0,
                pc: 2,
            },
            ObjectOp::ArraySetObject {
                array: 4,
                index: 5,
                src: 3,
                pc: 3,
            },
            ObjectOp::ArrayGetObject {
                dst: 6,
                array: 4,
                index: 5,
                pc: 4,
            },
            ObjectOp::SgetObject {
                dst: 7,
                field_index: 1,
                pc: 5,
            },
            ObjectOp::Invoke { pc: 6 },
            ObjectOp::MoveResult {
                dst: 8,
                wide: false,
                pc: 7,
            },
            ObjectOp::IfCmp {
                a: 0,
                b: 8,
                cmp: JitCmp::Ne,
                target: 13,
                pc: 8,
            },
            ObjectOp::IfCmp {
                a: 8,
                b: 7,
                cmp: JitCmp::Eq,
                target: 13,
                pc: 9,
            },
            ObjectOp::IfCmp {
                a: 8,
                b: 2,
                cmp: JitCmp::Eq,
                target: 13,
                pc: 10,
            },
            ObjectOp::Const { dst: 9, literal: 1 },
            ObjectOp::Return { src: 9, pc: 11 },
            ObjectOp::Const { dst: 9, literal: 0 },
            ObjectOp::Return { src: 9, pc: 12 },
        ];
        let invokes = vec![CompiledInvoke {
            pc: 6,
            method_index: 0,
            declaring_class_descriptor: None,
            kind: crate::dex_interpreter::DexInvokeKind::Static,
            range: false,
            argument_registers: smallvec::smallvec![6],
            can_direct_call: true,
        }];
        let (caller_fn, _) = cache
            .compile_object_ops_now(
                0,
                0x402,
                0,
                abi,
                caller_ops,
                CompiledMeta::new(HashMap::new(), invokes, 10),
            )
            .expect("compile caller");

        let str_handle = crate::dex_interpreter::intern_str(&std::rc::Rc::<str>::from("hello"));
        let ref_handle = crate::dex_interpreter::intern_str(&std::rc::Rc::<str>::from(
            "class:Ljava/lang/String;",
        ));
        let prev_handle = crate::dex_interpreter::intern_str(&std::rc::Rc::<str>::from("old"));
        assert_ne!(str_handle, 0);
        assert_ne!(ref_handle, 0);

        let mut tags = [REG_TAG_NULL as u8; 10];
        let mut words = [0u64; 10];
        tags[0] = REG_TAG_STRING as u8;
        words[0] = str_handle;
        tags[2] = REG_TAG_OBJECT as u8;
        words[2] = 1;
        tags[4] = REG_TAG_OBJECT as u8;
        words[4] = 1;
        tags[5] = REG_TAG_INT as u8;
        words[5] = 0;

        let mut obj_field_tags = [6u8];
        let mut obj_field_words = [prev_handle];
        let obj_hdrs = [
            JitObjectHeader::default(),
            JitObjectHeader {
                tags: obj_field_tags.as_mut_ptr(),
                words: obj_field_words.as_mut_ptr(),
                layout: 11,
                len: 1,
            },
        ];
        let mut arr_tags = [REG_TAG_STRING as u8];
        let mut arr_words = [prev_handle];
        let arr_hdrs = [
            JitArrayHeader::default(),
            JitArrayHeader {
                data: arr_words.as_mut_ptr() as *mut u8,
                tags: arr_tags.as_mut_ptr(),
                len: 1,
                kind: ARRAY_KIND_OBJECT,
            },
        ];
        let heap = JitHeapView {
            objects_ptr: obj_hdrs.as_ptr(),
            objects_len: obj_hdrs.len(),
            arrays_ptr: arr_hdrs.as_ptr(),
            arrays_len: arr_hdrs.len(),
            enum_ordinals_ptr: std::ptr::null(),
            enum_ordinals_len: 0,
        };
        let field_caches = [
            JitFieldCacheSlot {
                layout: 11,
                slot: 0,
                layout2: u32::MAX,
                slot2: 0,
            },
            JitFieldCacheSlot {
                layout: 11,
                slot: 0,
                layout2: u32::MAX,
                slot2: 0,
            },
            JitFieldCacheSlot {
                layout: 6,
                slot: ref_handle as u32,
                layout2: u32::MAX,
                slot2: 0,
            },
        ];
        let mut invoke_cache = JitInvokeCacheSlot::with_site(6, false, &[6]);
        invoke_cache.entries[0] = JitInvokeCacheTarget {
            expected_layout: crate::vm_abi::INVOKE_CACHE_DIRECT,
            register_count: 2,
            first_param_reg: 0,
            direct_safe: 1,
            _pad: [0; 7],
            entry: callee_fn.entry_ptr(),
            target: std::ptr::null(),
            callee_field_caches: std::ptr::null(),
            callee_invoke_caches: std::ptr::null(),
        };

        let mut mock_env = mock_env([0; 8], &[]);
        let status = unsafe {
            caller_fn.call_direct(
                (&mut mock_env as *mut MockEnv).cast(),
                tags.as_mut_ptr(),
                words.as_mut_ptr(),
                &heap,
                field_caches.as_ptr(),
                &invoke_cache,
            )
        };
        assert_eq!(status, (JIT_STATUS_RETURN_PRIM_TAG << 16) | 9);
        assert_eq!(words[9] as i32, 1);
        assert_eq!(tags[8], REG_TAG_STRING as u8);
        assert_eq!(words[8], str_handle);
        assert_eq!(tags[7], 6u8);
        assert_eq!(words[7], ref_handle);
        assert_eq!(obj_field_tags[0], REG_TAG_STRING as u8);
        assert_eq!(obj_field_words[0], str_handle);
        assert_eq!(arr_tags[0], REG_TAG_STRING as u8);
        assert_eq!(arr_words[0], str_handle);
        assert!(mock_env.invoked_at.is_empty());

        let mut overflow_frame = crate::dex_interpreter::DexFrame::new_zeroed(2);
        let huge = std::rc::Rc::<str>::from("x".repeat(5000));
        overflow_frame
            .set_register(0, crate::dex_interpreter::DexValue::String(huge.clone()))
            .expect("set huge string");
        assert_eq!(
            overflow_frame.read_tag_word(0),
            Some((crate::dex_interpreter::RegTag::BoxedString, 0))
        );
        assert_eq!(overflow_frame.read_boxed_str(0), Some(huge.as_ref()));
        overflow_frame
            .copy_register(1, 0)
            .expect("copy huge string");
        assert_eq!(
            overflow_frame.read_value(1).expect("read huge string"),
            crate::dex_interpreter::DexValue::String(huge)
        );
    }
}
