use super::*;

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_dex3oat_graph_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("WD_NO_JIT").is_none() && !jit_dex3oat_jit_enabled())
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_dex3oat_jit_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var_os("AESOP_FENESTRA_DEX3OAT_JIT").is_some()
            && std::env::var_os("AESOP_FENESTRA_DEX3OAT_GRAPH").is_none()
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_cgdiff_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("WD_CGDIFF").is_some())
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_sync_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("WD_JIT_SYNC").is_some())
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn compute_dex_aot_checksum(dex_files: &[Arc<DexFile>]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    mix(&(dex_files.len() as u64).to_le_bytes());
    for dex in dex_files {
        mix(dex.source_name().as_bytes());
        mix(dex.header_signature());
    }
    hash
}

// cite: art oat_file_assistant.cc#OatFileAssistant
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn aot_cache_dir(
    runtime_dir: Option<&Path>,
    app_data_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(app_dir) = runtime_dir
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        return Some(app_dir.join("oat"));
    }
    app_data_dir
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("oat"))
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) struct JitInvokeCache {
    pub(super) class_descriptor: Rc<str>,
    pub(super) resolved: Rc<ResolvedMethod>,
    pub(super) code: Rc<CachedCodeItem>,
    pub(super) compiled: crate::jit::CompiledObjectFn,
    pub(super) meta: Rc<crate::jit::CompiledMeta>,
    pub(super) register_count: u16,
    pub(super) first_param_reg: u16,
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[repr(C)]
pub(super) struct JitObjectEnv<'a, 'b> {
    pub(super) invoked: u8,
    pub(super) is_direct: u8,
    pub(super) direct_depth: u8,
    pub(super) _pad: u8,
    pub(super) frame: &'a mut DexFrame,
    pub(super) handler: &'a mut DexRunInvocationHandler<'b>,
    pub(super) invokes: &'a [crate::jit::CompiledInvoke],
    pub(super) invoke_caches: &'a [std::cell::UnsafeCell<JitInvokeCacheSlot>],
    pub(super) invoke_targets: &'a [std::cell::UnsafeCell<[Option<Box<dyn std::any::Any>>; 2]>],
    pub(super) field_caches: &'a [std::cell::UnsafeCell<JitFieldCacheSlot>],
    pub(super) outcome: Option<DexExecutionResult>,
    pub(super) last_result: Option<DexPendingResult>,
    pub(super) resume_pc: Option<u32>,
    pub(super) stop_result: Option<DexInvocationResult>,
    pub(super) stop_pc: u32,
    pub(super) hard_error: Option<FenestraError>,
    pub(super) direct_boxed_return: Option<DexInvocationResult>,
    pub(super) direct_stop_result: Option<(DexInvocationResult, u32)>,
    pub(super) code: &'a DexCodeItem,
}

// cite: art quick_trampoline_entrypoints.cc#artQuickToInterpreterBridge
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[repr(C)]
pub(super) struct JitDirectEnv {
    pub(super) invoked: u8,
    pub(super) is_direct: u8,
    pub(super) direct_depth: u8,
    pub(super) _pad: u8,
    pub(super) resume_pc: u32,
    pub(super) caller_env: *mut std::ffi::c_void,
    pub(super) callee_target: *const std::ffi::c_void,
    pub(super) callee_tags: *mut u8,
    pub(super) callee_words: *mut u64,
    pub(super) callee_boxed: *mut std::ffi::c_void,
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[inline]
unsafe fn find_root_jit_env_ptr(mut raw: *mut std::ffi::c_void) -> *mut std::ffi::c_void {
    while *(raw as *const u8).add(1) != 0 {
        raw = (*(raw as *const JitDirectEnv)).caller_env;
    }
    raw
}

// cite: art quick_trampoline_entrypoints.cc#artQuickToInterpreterBridge
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[inline]
pub(super) fn with_jit_env<F>(raw_env: *mut std::ffi::c_void, f: F) -> i32
where
    F: FnOnce(&mut JitObjectEnv<'_, '_>) -> i32,
{
    if unsafe { *(raw_env as *const u8).add(1) } == 0 {
        let env = unsafe { &mut *(raw_env as *mut JitObjectEnv<'_, '_>) };
        return f(env);
    }
    with_direct_jit_env(raw_env, f)
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[cold]
#[inline(never)]
pub(super) fn with_direct_jit_env<F>(raw_env: *mut std::ffi::c_void, f: F) -> i32
where
    F: FnOnce(&mut JitObjectEnv<'_, '_>) -> i32,
{
    let direct = unsafe { &mut *(raw_env as *mut JitDirectEnv) };
    if direct.callee_target.is_null() {
        direct.resume_pc = 0;
        return 1;
    }
    let root_ptr = unsafe { find_root_jit_env_ptr(raw_env) };
    let (program, base_depth) = unsafe {
        let root = &*(root_ptr as *const JitObjectEnv<'_, '_>);
        (
            root.handler.program as *const DexProgram,
            root.handler.depth,
        )
    };
    let program_ref: &DexProgram = unsafe { &*program };
    let cached = unsafe { &*(direct.callee_target as *const JitInvokeCache) };
    let meta = &*cached.meta;
    let mut direct_frame = unsafe {
        DexFrame::from_direct_stack(
            direct.callee_tags,
            direct.callee_words,
            direct.callee_boxed,
            cached.register_count,
        )
    };
    let mut direct_handler = DexRunInvocationHandler {
        program: program_ref,
        current_dex_file_index: cached.resolved.dex_file_index,
        current_class_descriptor: Some(Rc::clone(&cached.class_descriptor)),
        depth: base_depth + usize::from(direct.direct_depth),
    };
    let mut temp_env = JitObjectEnv {
        invoked: direct.invoked,
        is_direct: 0,
        direct_depth: direct.direct_depth,
        _pad: 0,
        frame: &mut direct_frame,
        handler: &mut direct_handler,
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
        code: &cached.code.code,
    };
    let status = f(&mut temp_env);
    let temp_invoked = temp_env.invoked;
    let temp_resume_pc = temp_env.resume_pc;
    let temp_hard_error = temp_env.hard_error;
    let temp_stop_result = temp_env.stop_result;
    let temp_stop_pc = temp_env.stop_pc;
    direct.callee_boxed = direct_frame.boxed_ptr_raw();
    direct.invoked |= temp_invoked;
    if let Some(pc) = temp_resume_pc {
        direct.resume_pc = pc;
    }
    if let Some(error) = temp_hard_error {
        unsafe {
            (*(root_ptr as *mut JitObjectEnv<'_, '_>)).hard_error = Some(error);
        }
    } else if let Some(stop) = temp_stop_result {
        unsafe {
            (*(root_ptr as *mut JitObjectEnv<'_, '_>)).direct_stop_result =
                Some((stop, temp_stop_pc));
        }
    }
    status
}

// cite: art quick_trampoline_entrypoints.cc#artQuickToInterpreterBridge
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_direct_finish(
    raw_env: *mut std::ffi::c_void,
    exit_status: i32,
) -> i32 {
    let direct = unsafe { &mut *(raw_env as *mut JitDirectEnv) };
    if direct.callee_target.is_null() {
        return crate::jit::JIT_STATUS_DIRECT_ERROR;
    }
    let root_ptr = unsafe { find_root_jit_env_ptr(raw_env) };
    let (program, base_depth, has_hard_error, direct_stop) = unsafe {
        let root = &mut *(root_ptr as *mut JitObjectEnv<'_, '_>);
        (
            root.handler.program as *const DexProgram,
            root.handler.depth,
            root.hard_error.is_some(),
            if exit_status == 3 {
                root.direct_stop_result.take()
            } else {
                None
            },
        )
    };
    let cached = unsafe { &*(direct.callee_target as *const JitInvokeCache) };
    if has_hard_error {
        unsafe {
            DexFrame::free_direct_boxed(direct.callee_boxed, cached.register_count);
        }
        direct.callee_boxed = std::ptr::null_mut();
        return crate::jit::JIT_STATUS_DIRECT_ERROR;
    }
    let program_ref: &DexProgram = unsafe { &*program };
    let meta = &*cached.meta;
    let callee_frame = unsafe {
        let frame = DexFrame::from_direct_copy(
            direct.callee_tags,
            direct.callee_words,
            direct.callee_boxed,
            cached.register_count,
        );
        DexFrame::free_direct_boxed(direct.callee_boxed, cached.register_count);
        frame
    };
    direct.callee_boxed = std::ptr::null_mut();
    let mut callee_handler = DexRunInvocationHandler {
        program: program_ref,
        current_dex_file_index: cached.resolved.dex_file_index,
        current_class_descriptor: Some(Rc::clone(&cached.class_descriptor)),
        depth: base_depth + usize::from(direct.direct_depth),
    };
    let (resume_pc, stop_result, stop_pc) = if exit_status == 3 {
        match direct_stop {
            Some((stop, pc)) => (None, Some(stop), pc),
            None => (Some(direct.resume_pc), None, 0),
        }
    } else {
        (Some(direct.resume_pc), None, 0)
    };
    direct.invoked = 1;
    let finished = program_ref.finish_compiled_object_frame(
        &cached.resolved,
        &cached.code,
        &callee_frame,
        meta,
        &mut callee_handler,
        exit_status,
        None,
        resume_pc,
        stop_result,
        stop_pc,
        None,
        true,
        None,
    );
    let Some(exec_result) = finished else {
        unsafe {
            (*(root_ptr as *mut JitObjectEnv<'_, '_>)).hard_error =
                Some(FenestraError::new(format!(
                    "direct JIT finish returned no outcome for {}",
                    cached.resolved.method.display_signature()
                )));
        }
        return crate::jit::JIT_STATUS_DIRECT_ERROR;
    };
    let mut ret_frame = unsafe {
        DexFrame::from_direct_stack(
            direct.callee_tags,
            direct.callee_words,
            std::ptr::null_mut(),
            1,
        )
    };
    match exec_result {
        Ok(DexExecutionResult::Void) => crate::jit::JIT_STATUS_RETURN_VOID,
        Ok(DexExecutionResult::Int(value)) => {
            let _ = ret_frame.set_int(0, value);
            crate::jit::JIT_STATUS_RETURN_PRIM_TAG << 16
        }
        Ok(DexExecutionResult::Value(value)) => {
            if ret_frame.try_set_unboxed_value(0, &value) {
                let tag_kind = match &value {
                    DexValue::Int(_) | DexValue::Float(_) | DexValue::Long(_) => {
                        crate::jit::JIT_STATUS_RETURN_PRIM_TAG
                    }
                    _ => crate::jit::JIT_STATUS_RETURN_OBJ_TAG,
                };
                tag_kind << 16
            } else {
                unsafe {
                    (*(root_ptr as *mut JitObjectEnv<'_, '_>)).direct_boxed_return =
                        Some(DexInvocationResult::Value(value));
                }
                crate::jit::JIT_STATUS_DIRECT_BOXED_RETURN
            }
        }
        Ok(other) => {
            let inv_res = invocation_result_from_execution(other);
            unsafe {
                (*(root_ptr as *mut JitObjectEnv<'_, '_>)).direct_boxed_return = Some(inv_res);
            }
            crate::jit::JIT_STATUS_DIRECT_BOXED_RETURN
        }
        Err(error) => {
            let wrapped = method_execution_error(&cached.resolved, error);
            unsafe {
                (*(root_ptr as *mut JitObjectEnv<'_, '_>)).hard_error = Some(wrapped);
            }
            crate::jit::JIT_STATUS_DIRECT_ERROR
        }
    }
}

// cite: art quick_trampoline_entrypoints.cc#artQuickToInterpreterBridge
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_take_direct_return(
    raw_env: *mut std::ffi::c_void,
    callee_env: *mut std::ffi::c_void,
    packed_result: u32,
    pc: u32,
    d_status: i32,
) -> i32 {
    let callee = unsafe { &mut *(callee_env as *mut JitDirectEnv) };
    let mut direct_result: Option<DexInvocationResult> = None;
    if !callee.callee_boxed.is_null() {
        let reg_count = if callee.callee_target.is_null() {
            crate::jit::DIRECT_CALL_MAX_REGS
        } else {
            unsafe { (*(callee.callee_target as *const JitInvokeCache)).register_count }
        };
        if d_status == crate::jit::JIT_STATUS_RETURN_VOID {
            direct_result = Some(DexInvocationResult::Void);
        } else if (d_status >> 16) == crate::jit::JIT_STATUS_RETURN_PRIM_TAG {
            let src_reg = (d_status & 0xffff) as u16;
            let callee_frame = unsafe {
                DexFrame::from_direct_stack(
                    callee.callee_tags,
                    callee.callee_words,
                    callee.callee_boxed,
                    reg_count,
                )
            };
            if let Some(exec_res) = callee_frame.read_return_primitive(src_reg) {
                direct_result = Some(invocation_result_from_execution(exec_res));
            }
        } else if (d_status >> 16) == crate::jit::JIT_STATUS_RETURN_OBJ_TAG {
            let src_reg = (d_status & 0xffff) as u16;
            let callee_frame = unsafe {
                DexFrame::from_direct_stack(
                    callee.callee_tags,
                    callee.callee_words,
                    callee.callee_boxed,
                    reg_count,
                )
            };
            let value = callee_frame.read_value(src_reg).unwrap_or(DexValue::Null);
            direct_result = Some(DexInvocationResult::Value(value));
        }
        unsafe {
            DexFrame::free_direct_boxed(callee.callee_boxed, reg_count);
        }
        callee.callee_boxed = std::ptr::null_mut();
    }
    if d_status == crate::jit::JIT_STATUS_DIRECT_ERROR {
        return 3;
    }
    let outcome = match direct_result {
        Some(res) => Some(res),
        None => {
            let root_ptr = unsafe { find_root_jit_env_ptr(raw_env) };
            unsafe {
                (*(root_ptr as *mut JitObjectEnv<'_, '_>))
                    .direct_boxed_return
                    .take()
            }
        }
    };
    with_jit_env(raw_env, |env| {
        env.invoked = 1;
        match outcome {
            Some(res) => jit_apply_invoke_result(env, packed_result, pc, Ok(res)),
            None => {
                env.hard_error = Some(FenestraError::new(format!(
                    "direct JIT return status {d_status} missing boxed payload"
                )));
                3
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_register(reg: u32, env: &mut JitObjectEnv, pc: u32) -> Option<u16> {
    match u16::try_from(reg) {
        Ok(register) => Some(register),
        Err(_) => {
            env.resume_pc = Some(pc);
            None
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_frame_value(env: &mut JitObjectEnv, reg: u32, pc: u32) -> Option<DexValue> {
    let register = jit_register(reg, env, pc)?;
    match env.frame.read_value(register) {
        Ok(value) => Some(value),
        Err(_) => {
            env.resume_pc = Some(pc);
            None
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_frame_int(env: &mut JitObjectEnv, reg: u32, pc: u32) -> Option<i32> {
    let register = jit_register(reg, env, pc)?;
    match env.frame.read_int(register) {
        Ok(value) => Some(value),
        Err(_) => {
            env.resume_pc = Some(pc);
            None
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_store_value(env: &mut JitObjectEnv, dst: u32, value: DexValue, pc: u32) -> i32 {
    let Some(register) = jit_register(dst, env, pc) else {
        return 1;
    };
    match env.frame.set_register(register, value) {
        Ok(()) => 0,
        Err(_) => {
            env.resume_pc = Some(pc);
            1
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_get_int(env: *mut std::ffi::c_void, reg: u32, pc: u32) -> i64 {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    match jit_frame_int(env, reg, pc) {
        Some(value) => i64::from(value as u32),
        None => 1i64 << 32,
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_set_int(env: *mut std::ffi::c_void, reg: u32, val: i32) {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    if let Ok(register) = u16::try_from(reg) {
        let _ = env.frame.set_int(register, val);
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_seed_field_inline_cache(
    program: &DexProgram,
    dex_file_index: usize,
    field_index: u32,
    object_id: u64,
) -> Option<(u32, u16)> {
    let Ok(resolved) = program.resolved_instance_field(dex_file_index, field_index) else {
        return None;
    };
    let signature = match &resolved {
        Some(resolved) => Rc::clone(&resolved.signature),
        None => match program.field_signature_by_index(dex_file_index, field_index) {
            Ok(sig) => sig,
            Err(_) => return None,
        },
    };
    let mut cache = None;
    let _ = program
        .runtime
        .heap
        .borrow()
        .instance_fields
        .object_field_cached(object_id, &signature, &mut cache);
    if cache.is_some() {
        program.store_field_inline_cache(dex_file_index, field_index, cache);
    }
    cache
}

// cite: art profiling_info.h#InlineCache
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[inline]
pub(super) fn jit_update_field_cache(env: &JitObjectEnv, site: u32, layout: u32, slot: u16) {
    if let Some(cell) = env.field_caches.get(site as usize) {
        let slot = u32::from(slot);
        unsafe {
            let entry = &mut *cell.get();
            if entry.layout == layout || entry.layout == u32::MAX - 1 {
                entry.layout = layout;
                entry.slot = slot;
            } else if entry.layout2 == layout || entry.layout2 == u32::MAX - 1 {
                entry.layout2 = layout;
                entry.slot2 = slot;
            } else {
                entry.layout2 = entry.layout;
                entry.slot2 = entry.slot;
                entry.layout = layout;
                entry.slot = slot;
            }
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[inline]
pub(super) fn jit_update_field_cache_u32(env: &JitObjectEnv, site: u32, layout: u32, slot: u32) {
    if let Some(cell) = env.field_caches.get(site as usize) {
        unsafe {
            *cell.get() = JitFieldCacheSlot {
                layout,
                slot,
                layout2: u32::MAX - 1,
                slot2: u32::MAX,
            };
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
#[inline]
pub(super) fn jit_update_field_cache_u64(env: &JitObjectEnv, site: u32, tag: u32, value: u64) {
    if let Some(cell) = env.field_caches.get(site as usize) {
        unsafe {
            *cell.get() = JitFieldCacheSlot {
                layout: tag,
                slot: value as u32,
                layout2: u32::MAX - 1,
                slot2: (value >> 32) as u32,
            };
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_iget_int(
    env: *mut std::ffi::c_void,
    dst: u32,
    obj: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let dex = env.handler.current_dex_file_index;
        let program = env.handler.program;
        if let (Ok(dst_reg), Ok(obj_reg)) = (u16::try_from(dst), u16::try_from(obj)) {
            if let Some(object_id) = env.frame.read_object_id(obj_reg) {
                if let Some((ic_layout, ic_slot)) = program.field_inline_cache(dex, field_index) {
                    let hit = {
                        let runtime = program.runtime.heap.borrow();
                        match runtime
                            .instance_fields
                            .object_field_if_layout(object_id, ic_layout, ic_slot)
                        {
                            Some(DexValue::Int(value)) => Some(Ok(value)),
                            Some(DexValue::Float(value)) => Some(Err(value)),
                            _ => None,
                        }
                    };
                    match hit {
                        Some(Ok(value)) => {
                            let _ = env.frame.set_int(dst_reg, value);
                            jit_update_field_cache(env, site, ic_layout, ic_slot);
                            return 0;
                        }
                        Some(Err(value)) => {
                            let _ = env.frame.set_float(dst_reg, value);
                            jit_update_field_cache(env, site, ic_layout, ic_slot);
                            return 0;
                        }
                        None => {}
                    }
                }
                let Some(object) = jit_frame_value(env, obj, pc) else {
                    return 1;
                };
                let access = DexFieldAccess {
                    field_index,
                    destination_register: dst_reg,
                    object_register: obj_reg,
                    object,
                };
                let status = match env.handler.read_instance_field(access) {
                    Ok(DexValue::Int(value)) => {
                        let _ = env.frame.set_int(dst_reg, value);
                        0
                    }
                    Ok(DexValue::Float(value)) => {
                        let _ = env.frame.set_float(dst_reg, value);
                        0
                    }
                    _ => {
                        env.resume_pc = Some(pc);
                        return 1;
                    }
                };
                if let Some((layout, slot)) =
                    jit_seed_field_inline_cache(program, dex, field_index, object_id)
                {
                    jit_update_field_cache(env, site, layout, slot);
                }
                return status;
            }
        }
        let Some(object) = jit_frame_value(env, obj, pc) else {
            return 1;
        };
        let access = DexFieldAccess {
            field_index,
            destination_register: dst as u16,
            object_register: obj as u16,
            object,
        };
        match env.handler.read_instance_field(access) {
            Ok(DexValue::Int(value)) => jit_store_value(env, dst, DexValue::Int(value), pc),
            Ok(DexValue::Float(value)) => jit_store_value(env, dst, DexValue::Float(value), pc),
            _ => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_aget(
    env: *mut std::ffi::c_void,
    dst: u32,
    array: u32,
    index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Some(index_i32) = jit_frame_int(env, index, pc) else {
            return 1;
        };
        if let (Some(array_id), Ok(idx)) = (
            env.frame.read_object_id(array as u16),
            usize::try_from(index_i32),
        ) {
            let runtime = env.handler.program.runtime.heap.borrow();
            if let Some(entry) = runtime.array_entries.get_by_id(array_id) {
                match entry {
                    RuntimeArray::Byte(_) | RuntimeArray::Int(_) => {
                        if let Some(val) = entry.get_int(idx) {
                            drop(runtime);
                            return match env.frame.set_int(dst as u16, val) {
                                Ok(()) => 0,
                                Err(_) => {
                                    env.resume_pc = Some(pc);
                                    1
                                }
                            };
                        }
                    }
                    RuntimeArray::Long(values) => {
                        if let Some(&val) = values.get(idx) {
                            drop(runtime);
                            return match env.frame.set_long(dst as u16, val) {
                                Ok(()) => 0,
                                Err(_) => {
                                    env.resume_pc = Some(pc);
                                    1
                                }
                            };
                        }
                    }
                    RuntimeArray::Object { .. } => {
                        if let Some((tag, word)) = entry.get_tag_word(idx) {
                            match tag {
                                FIELD_TAG_OBJECT => {
                                    drop(runtime);
                                    return match env.frame.set_object_id(dst as u16, word) {
                                        Ok(()) => 0,
                                        Err(_) => {
                                            env.resume_pc = Some(pc);
                                            1
                                        }
                                    };
                                }
                                FIELD_TAG_NULL => {
                                    drop(runtime);
                                    return match env.frame.set_null(dst as u16) {
                                        Ok(()) => 0,
                                        Err(_) => {
                                            env.resume_pc = Some(pc);
                                            1
                                        }
                                    };
                                }
                                FIELD_TAG_INT => {
                                    drop(runtime);
                                    return match env.frame.set_int(dst as u16, word as u32 as i32) {
                                        Ok(()) => 0,
                                        Err(_) => {
                                            env.resume_pc = Some(pc);
                                            1
                                        }
                                    };
                                }
                                FIELD_TAG_FLOAT => {
                                    drop(runtime);
                                    return match env
                                        .frame
                                        .set_float(dst as u16, f32::from_bits(word as u32))
                                    {
                                        Ok(()) => 0,
                                        Err(_) => {
                                            env.resume_pc = Some(pc);
                                            1
                                        }
                                    };
                                }
                                FIELD_TAG_STRING | FIELD_TAG_REFERENCE => {
                                    drop(runtime);
                                    return match env
                                        .frame
                                        .set_unboxed_tag_word(dst as u16, tag, word)
                                    {
                                        Ok(()) => 0,
                                        Err(_) => {
                                            env.resume_pc = Some(pc);
                                            1
                                        }
                                    };
                                }
                                _ => {}
                            }
                        }
                        if let Some(val) = entry.get_value(idx) {
                            drop(runtime);
                            return jit_store_value(env, dst, val, pc);
                        }
                    }
                }
            }
        }
        let Some(array_val) = jit_frame_value(env, array, pc) else {
            return 1;
        };
        let read = DexArrayRead {
            destination_register: dst as u16,
            array_register: array as u16,
            index_register: index as u16,
            array: array_val,
            index: index_i32,
        };
        match env.handler.read_array(read) {
            Ok(value) => jit_store_value(env, dst, value, pc),
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#AGET_WIDE
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_aget_wide(
    env: *mut std::ffi::c_void,
    dst: u32,
    array: u32,
    index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Some(index_i32) = jit_frame_int(env, index, pc) else {
            return 1;
        };
        if let (Some(array_id), Ok(idx)) = (
            env.frame.read_object_id(array as u16),
            usize::try_from(index_i32),
        ) {
            if let Some(val) = env
                .handler
                .program
                .runtime
                .heap
                .borrow()
                .array_entries
                .read_long_by_id(array_id, idx)
            {
                return match env.frame.set_long_pair(dst as u16, val) {
                    Ok(()) => 0,
                    Err(_) => {
                        env.resume_pc = Some(pc);
                        1
                    }
                };
            }
        }
        let Some(array_val) = jit_frame_value(env, array, pc) else {
            return 1;
        };
        let read = DexArrayRead {
            destination_register: dst as u16,
            array_register: array as u16,
            index_register: index as u16,
            array: array_val,
            index: index_i32,
        };
        match env.handler.read_array(read) {
            Ok(DexValue::Long(value)) => match env.frame.set_long_pair(dst as u16, value) {
                Ok(()) => 0,
                Err(_) => {
                    env.resume_pc = Some(pc);
                    1
                }
            },
            _ => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_move(env: *mut std::ffi::c_void, dst: u32, src: u32) {
    if unsafe { *(env as *const u8).add(1) } != 0 {
        let direct = unsafe { &mut *(env as *mut JitDirectEnv) };
        if let (Ok(d), Ok(s)) = (u16::try_from(dst), u16::try_from(src)) {
            let reg_count = if direct.callee_target.is_null() {
                crate::jit::DIRECT_CALL_MAX_REGS
            } else {
                unsafe { (*(direct.callee_target as *const JitInvokeCache)).register_count }
            };
            let mut frame = unsafe {
                DexFrame::from_direct_stack(
                    direct.callee_tags,
                    direct.callee_words,
                    direct.callee_boxed,
                    reg_count,
                )
            };
            let _ = frame.copy_register(d, s);
            direct.callee_boxed = frame.boxed_ptr_raw();
        }
        return;
    }
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    if let (Ok(dst), Ok(src)) = (u16::try_from(dst), u16::try_from(src)) {
        let _ = env.frame.copy_register(dst, src);
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_iget_object(
    env: *mut std::ffi::c_void,
    dst: u32,
    obj: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let dex = env.handler.current_dex_file_index;
        let program = env.handler.program;
        if let (Ok(dst_reg), Ok(obj_reg)) = (u16::try_from(dst), u16::try_from(obj)) {
            if let Some(object_id) = env.frame.read_object_id(obj_reg) {
                if let Some((ic_layout, ic_slot)) = program.field_inline_cache(dex, field_index) {
                    let fast = {
                        let runtime = program.runtime.heap.borrow();
                        match runtime
                            .instance_fields
                            .object_field_tag_word_if_layout(object_id, ic_layout, ic_slot)
                        {
                            Some((FIELD_TAG_OBJECT, word)) => {
                                Some(Ok(Some((FIELD_TAG_OBJECT, word))))
                            }
                            Some((FIELD_TAG_STRING, word)) => {
                                Some(Ok(Some((FIELD_TAG_STRING, word))))
                            }
                            Some((FIELD_TAG_REFERENCE, word)) => {
                                Some(Ok(Some((FIELD_TAG_REFERENCE, word))))
                            }
                            Some((FIELD_TAG_NULL, _)) => Some(Ok(None)),
                            _ => runtime
                                .instance_fields
                                .object_field_if_layout(object_id, ic_layout, ic_slot)
                                .map(Err),
                        }
                    };
                    match fast {
                        Some(Ok(Some((tag, word)))) => {
                            let _ = env.frame.set_unboxed_tag_word(dst_reg, tag, word);
                            jit_update_field_cache(env, site, ic_layout, ic_slot);
                            return 0;
                        }
                        Some(Ok(None)) => {
                            let _ = env.frame.set_null(dst_reg);
                            jit_update_field_cache(env, site, ic_layout, ic_slot);
                            return 0;
                        }
                        Some(Err(value)) => {
                            if env.frame.set_register_from_value(dst_reg, &value).is_ok() {
                                jit_update_field_cache(env, site, ic_layout, ic_slot);
                                return 0;
                            }
                            env.resume_pc = Some(pc);
                            return 1;
                        }
                        None => {}
                    }
                }
                let Some(object) = jit_frame_value(env, obj, pc) else {
                    return 1;
                };
                let access = DexFieldAccess {
                    field_index,
                    destination_register: dst_reg,
                    object_register: obj_reg,
                    object,
                };
                let status = match env.handler.read_instance_field(access) {
                    Ok(value) => jit_store_value(env, dst, value, pc),
                    Err(_) => {
                        env.resume_pc = Some(pc);
                        return 1;
                    }
                };
                if let Some((layout, slot)) =
                    jit_seed_field_inline_cache(program, dex, field_index, object_id)
                {
                    jit_update_field_cache(env, site, layout, slot);
                }
                return status;
            }
        }
        let Some(object) = jit_frame_value(env, obj, pc) else {
            return 1;
        };
        let access = DexFieldAccess {
            field_index,
            destination_register: dst as u16,
            object_register: obj as u16,
            object,
        };
        match env.handler.read_instance_field(access) {
            Ok(value) => jit_store_value(env, dst, value, pc),
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_iput_field(
    env: *mut std::ffi::c_void,
    val: u32,
    obj: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let dex = env.handler.current_dex_file_index;
        let program = env.handler.program;
        if let (Ok(val_reg), Ok(obj_reg)) = (u16::try_from(val), u16::try_from(obj)) {
            if let Some(object_id) = env.frame.read_object_id(obj_reg) {
                if let Some((ic_layout, ic_slot)) = program.field_inline_cache(dex, field_index) {
                    let Ok(value) = env.frame.read_value(val_reg) else {
                        env.resume_pc = Some(pc);
                        return 1;
                    };
                    if program
                        .runtime
                        .heap
                        .borrow_mut()
                        .instance_fields
                        .set_object_field_if_layout(object_id, ic_layout, ic_slot, value)
                    {
                        env.invoked = 1;
                        jit_update_field_cache(env, site, ic_layout, ic_slot);
                        return 0;
                    }
                }
                let Some(value) = jit_frame_value(env, val, pc) else {
                    return 1;
                };
                let Some(object) = jit_frame_value(env, obj, pc) else {
                    return 1;
                };
                let write = DexFieldWrite {
                    field_index,
                    value_register: val_reg,
                    object_register: obj_reg,
                    value,
                    object,
                };
                match env.handler.write_instance_field(write) {
                    Ok(()) => {
                        env.invoked = 1;
                        if let Some((layout, slot)) =
                            jit_seed_field_inline_cache(program, dex, field_index, object_id)
                        {
                            jit_update_field_cache(env, site, layout, slot);
                        }
                        return 0;
                    }
                    Err(_) => {
                        env.resume_pc = Some(pc);
                        return 1;
                    }
                }
            }
        }
        let Some(value) = jit_frame_value(env, val, pc) else {
            return 1;
        };
        let Some(object) = jit_frame_value(env, obj, pc) else {
            return 1;
        };
        if instance_field_owner_key(&object).is_none() {
            env.resume_pc = Some(pc);
            return 1;
        }
        let write = DexFieldWrite {
            field_index,
            value_register: val as u16,
            object_register: obj as u16,
            value,
            object,
        };
        match env.handler.write_instance_field(write) {
            Ok(()) => {
                env.invoked = 1;
                0
            }
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art nterp.cc#NterpGetStaticField
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_static_field_class_initialized(
    program: &DexProgram,
    dex_file_index: usize,
    field_index: u32,
) -> bool {
    let Ok(field) = program.field_id(dex_file_index, field_index) else {
        return false;
    };
    program
        .runtime
        .vm
        .borrow()
        .initialized_classes
        .contains(&field.class_descriptor)
}

// cite: art nterp.cc#NterpGetStaticField
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_seed_static_final_cache(
    env: &JitObjectEnv,
    site: u32,
    field_index: u32,
    value: &DexValue,
) {
    let dex = env.handler.current_dex_file_index;
    let Ok(Some(resolved)) = env.handler.program.resolved_static_field(dex, field_index) else {
        return;
    };
    if resolved.access_flags & DEX_ACC_FINAL == 0 {
        return;
    }
    // cite: art class_linker.cc#ClassLinker::InitializeClass
    if !env
        .handler
        .program
        .runtime
        .vm
        .borrow()
        .initialized_classes
        .contains(&resolved.field.class_descriptor)
    {
        return;
    }
    match value {
        DexValue::Null => jit_update_field_cache_u64(env, site, u32::from(FIELD_TAG_NULL), 0),
        DexValue::Int(v) => {
            jit_update_field_cache_u32(env, site, u32::from(FIELD_TAG_INT), *v as u32)
        }
        DexValue::Float(v) => {
            jit_update_field_cache_u32(env, site, u32::from(FIELD_TAG_FLOAT), v.to_bits())
        }
        DexValue::Object(obj) => {
            jit_update_field_cache_u64(env, site, u32::from(FIELD_TAG_OBJECT), obj.id)
        }
        DexValue::String(s) => {
            let handle = dex_interpreter::intern_str(s);
            if handle != 0 {
                jit_update_field_cache_u64(env, site, u32::from(FIELD_TAG_STRING), handle);
            }
        }
        DexValue::Reference(r) => {
            let handle = dex_interpreter::intern_str(r);
            if handle != 0 {
                jit_update_field_cache_u64(env, site, u32::from(FIELD_TAG_REFERENCE), handle);
            }
        }
        DexValue::Long(v) => {
            jit_update_field_cache_u64(env, site, u32::from(FIELD_TAG_LONG), *v as u64)
        }
        _ => {}
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_sget_int(
    env: *mut std::ffi::c_void,
    dst: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        if !jit_static_field_class_initialized(
            env.handler.program,
            env.handler.current_dex_file_index,
            field_index,
        ) {
            env.invoked = 1;
        }
        let access = DexStaticFieldAccess {
            field_index,
            destination_register: dst as u16,
        };
        match env.handler.read_static_field(access) {
            Ok(DexStaticFieldReadResult::Value(
                value @ (DexValue::Int(_) | DexValue::Float(_)),
            )) => {
                jit_seed_static_final_cache(env, site, field_index, &value);
                jit_store_value(env, dst, value, pc)
            }
            Ok(DexStaticFieldReadResult::Throw(exception)) => {
                env.invoked = 1;
                env.stop_result = Some(DexInvocationResult::Throw(exception));
                env.stop_pc = pc;
                3
            }
            Ok(DexStaticFieldReadResult::Parked(execution)) => {
                env.invoked = 1;
                env.stop_result = Some(DexInvocationResult::Parked(execution));
                env.stop_pc = pc;
                3
            }
            Err(error) => {
                env.invoked = 1;
                env.hard_error = Some(error);
                3
            }
            _ => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_sget_object(
    env: *mut std::ffi::c_void,
    dst: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        if !jit_static_field_class_initialized(
            env.handler.program,
            env.handler.current_dex_file_index,
            field_index,
        ) {
            env.invoked = 1;
        }
        let access = DexStaticFieldAccess {
            field_index,
            destination_register: dst as u16,
        };
        match env.handler.read_static_field(access) {
            Ok(DexStaticFieldReadResult::Value(value)) => {
                jit_seed_static_final_cache(env, site, field_index, &value);
                jit_store_value(env, dst, value, pc)
            }
            Ok(DexStaticFieldReadResult::Throw(exception)) => {
                env.invoked = 1;
                env.stop_result = Some(DexInvocationResult::Throw(exception));
                env.stop_pc = pc;
                3
            }
            Ok(DexStaticFieldReadResult::Parked(execution)) => {
                env.invoked = 1;
                env.stop_result = Some(DexInvocationResult::Parked(execution));
                env.stop_pc = pc;
                3
            }
            Err(error) => {
                env.invoked = 1;
                env.hard_error = Some(error);
                3
            }
        }
    })
}

// cite: art nterp.cc#NterpGetStaticField
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_sget_long(
    env: *mut std::ffi::c_void,
    dst: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        if !jit_static_field_class_initialized(
            env.handler.program,
            env.handler.current_dex_file_index,
            field_index,
        ) {
            env.invoked = 1;
        }
        let access = DexStaticFieldAccess {
            field_index,
            destination_register: dst as u16,
        };
        match env.handler.read_static_field(access) {
            Ok(DexStaticFieldReadResult::Value(value @ DexValue::Long(long_value))) => {
                jit_seed_static_final_cache(env, site, field_index, &value);
                match env.frame.set_long_pair(dst as u16, long_value) {
                    Ok(()) => 0,
                    Err(_) => {
                        env.resume_pc = Some(pc);
                        1
                    }
                }
            }
            Ok(DexStaticFieldReadResult::Throw(exception)) => {
                env.invoked = 1;
                env.stop_result = Some(DexInvocationResult::Throw(exception));
                env.stop_pc = pc;
                3
            }
            Ok(DexStaticFieldReadResult::Parked(execution)) => {
                env.invoked = 1;
                env.stop_result = Some(DexInvocationResult::Parked(execution));
                env.stop_pc = pc;
                3
            }
            Err(error) => {
                env.invoked = 1;
                env.hard_error = Some(error);
                3
            }
            _ => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#SPUT
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_sput_field(
    env: *mut std::ffi::c_void,
    val: u32,
    field_index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Some(value) = jit_frame_value(env, val, pc) else {
            return 1;
        };
        env.invoked = 1;
        let write = DexStaticFieldWrite {
            field_index,
            value_register: val as u16,
            value,
        };
        match env.handler.write_static_field(write) {
            Ok(DexStaticFieldWriteResult::Complete) => 0,
            Ok(DexStaticFieldWriteResult::Throw(exception)) => {
                env.stop_result = Some(DexInvocationResult::Throw(exception));
                env.stop_pc = pc;
                3
            }
            Ok(DexStaticFieldWriteResult::Parked(execution)) => {
                env.stop_result = Some(DexInvocationResult::Parked(execution));
                env.stop_pc = pc;
                3
            }
            Err(error) => {
                env.hard_error = Some(error);
                3
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#REM_FLOAT
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_frem(a: f32, b: f32) -> f32 {
    a % b
}

// cite: art interpreter_switch_impl-inl.h#REM_DOUBLE
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_drem(a: f64, b: f64) -> f64 {
    a % b
}

// cite: art interpreter_switch_impl-inl.h#FILLED_NEW_ARRAY, FILLED_NEW_ARRAY_RANGE
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_filled_new_array(
    env: *mut std::ffi::c_void,
    pc: u32,
    packed_result: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Ok(array) =
            dex_interpreter::read_filled_new_array_at_pc(env.code, env.frame, pc as usize)
        else {
            env.resume_pc = Some(pc);
            return 1;
        };
        env.invoked = 1;
        let outcome = env
            .handler
            .allocate_filled_array(array)
            .map(DexInvocationResult::Value);
        jit_apply_invoke_result(env, packed_result, pc, outcome)
    })
}

// cite: libcore Enum.java#ordinal
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_enum_ordinal(env: *mut std::ffi::c_void, obj: u32, pc: u32) -> i64 {
    i64::from(with_jit_env(env, |env| {
        let Ok(value) = env.frame.read_value(obj as u16) else {
            env.resume_pc = Some(pc);
            return -1;
        };
        match env.handler.program.enum_ordinal_value(&value) {
            Some(ord) if ord >= 0 => ord,
            _ => {
                env.resume_pc = Some(pc);
                -1
            }
        }
    }))
}

// cite: libcore Enum.java#compareTo
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_enum_compare_to(
    env: *mut std::ffi::c_void,
    dst: u32,
    a: u32,
    b: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let (Ok(va), Ok(vb)) = (
            env.frame.read_value(a as u16),
            env.frame.read_value(b as u16),
        ) else {
            env.resume_pc = Some(pc);
            return 1;
        };
        let args = [va, vb];
        match env.handler.program.enum_compare_to(&args) {
            Some(diff) => jit_store_value(env, dst, DexValue::Int(diff), pc),
            None => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#IF_EQ, IF_NE
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_values_eq(
    env: *mut std::ffi::c_void,
    a: u32,
    b: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let (Ok(va), Ok(vb)) = (
            env.frame.read_value(a as u16),
            env.frame.read_value(b as u16),
        ) else {
            env.resume_pc = Some(pc);
            return -1;
        };
        i32::from(va == vb)
    })
}

// cite: art interpreter_switch_impl-inl.h#FILL_ARRAY_DATA
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_fill_array_data(
    env: *mut std::ffi::c_void,
    _array: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        env.invoked = 1;
        match dex_interpreter::fill_array_data_at_pc(env.code, env.frame, pc as usize, env.handler)
        {
            Ok(()) => 0,
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#INSTANCE_OF
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_instance_of(
    env: *mut std::ffi::c_void,
    dst: u32,
    reg: u32,
    type_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        if let (Ok(dst_reg), Ok(src_reg)) = (u16::try_from(dst), u16::try_from(reg)) {
            if let Ok(Some(src_desc)) = env.frame.value_class_descriptor(src_reg) {
                let dex = env.handler.current_dex_file_index;
                let program = env.handler.program;
                if let Ok(target_desc) = program.type_descriptor_value(dex, type_index) {
                    if reference_descriptor(&target_desc) == Some(target_desc.as_ref()) {
                        let matched =
                            i32::from(program.descriptor_matches_type(src_desc, &target_desc));
                        if let Some(object_id) = env.frame.read_object_id(src_reg) {
                            if let Some(layout) = program
                                .runtime
                                .heap
                                .borrow()
                                .instance_fields
                                .header_layout(object_id)
                            {
                                jit_update_field_cache(env, site, layout, matched as u16);
                            }
                        }
                        return match env.frame.set_int(dst_reg, matched) {
                            Ok(()) => 0,
                            Err(_) => {
                                env.resume_pc = Some(pc);
                                1
                            }
                        };
                    }
                }
            }
        }
        let Some(value) = jit_frame_value(env, reg, pc) else {
            return 1;
        };
        let check = DexInstanceOf {
            type_index,
            destination_register: dst as u16,
            value_register: reg as u16,
            value,
        };
        match env.handler.instance_of(check) {
            Ok(value) => {
                if let Ok(src_reg) = u16::try_from(reg) {
                    if let Some(object_id) = env.frame.read_object_id(src_reg) {
                        if let Some(layout) = env
                            .handler
                            .program
                            .runtime
                            .heap
                            .borrow()
                            .instance_fields
                            .header_layout(object_id)
                        {
                            jit_update_field_cache(env, site, layout, value as u16);
                        }
                    }
                }
                jit_store_value(env, dst, DexValue::Int(value), pc)
            }
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art dex_instruction_list.h#THROW
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_bail(env: *mut std::ffi::c_void, pc: u32) -> i32 {
    if unsafe { *(env as *const u8).add(1) } != 0 {
        let direct = unsafe { &mut *(env as *mut JitDirectEnv) };
        direct.resume_pc = pc;
        return 1;
    }
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    env.resume_pc = Some(pc);
    1
}

// cite: art nterp.cc#NterpGetInstanceFieldOffset
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_iget_long(
    env: *mut std::ffi::c_void,
    dst: u32,
    obj: u32,
    field_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let dex = env.handler.current_dex_file_index;
        let program = env.handler.program;
        if let (Ok(dst_reg), Ok(obj_reg)) = (u16::try_from(dst), u16::try_from(obj)) {
            if let Some(object_id) = env.frame.read_object_id(obj_reg) {
                if let Some((ic_layout, ic_slot)) = program.field_inline_cache(dex, field_index) {
                    let hit = {
                        let runtime = program.runtime.heap.borrow();
                        match runtime
                            .instance_fields
                            .object_field_if_layout(object_id, ic_layout, ic_slot)
                        {
                            Some(DexValue::Long(value)) => Some(value),
                            _ => None,
                        }
                    };
                    if let Some(value) = hit {
                        let _ = env.frame.set_long_pair(dst_reg, value);
                        jit_update_field_cache(env, site, ic_layout, ic_slot);
                        return 0;
                    }
                }
                let Some(object) = jit_frame_value(env, obj, pc) else {
                    return 1;
                };
                let access = DexFieldAccess {
                    field_index,
                    destination_register: dst_reg,
                    object_register: obj_reg,
                    object,
                };
                let status = match env.handler.read_instance_field(access) {
                    Ok(DexValue::Long(value)) => {
                        let _ = env.frame.set_long_pair(dst_reg, value);
                        0
                    }
                    _ => {
                        env.resume_pc = Some(pc);
                        return 1;
                    }
                };
                if let Some((layout, slot)) =
                    jit_seed_field_inline_cache(program, dex, field_index, object_id)
                {
                    jit_update_field_cache(env, site, layout, slot);
                }
                return status;
            }
        }
        let Some(object) = jit_frame_value(env, obj, pc) else {
            return 1;
        };
        let access = DexFieldAccess {
            field_index,
            destination_register: dst as u16,
            object_register: obj as u16,
            object,
        };
        match env.handler.read_instance_field(access) {
            Ok(DexValue::Long(value)) => match env.frame.set_long_pair(dst as u16, value) {
                Ok(()) => 0,
                Err(_) => {
                    env.resume_pc = Some(pc);
                    1
                }
            },
            _ => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#ARRAY_LENGTH
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_array_length(
    env: *mut std::ffi::c_void,
    dst: u32,
    array: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        if let Some(array_id) = env.frame.read_object_id(array as u16) {
            if let Some(len) = env
                .handler
                .program
                .runtime
                .heap
                .borrow()
                .array_entries
                .len_by_id(array_id)
                .and_then(|len| i32::try_from(len).ok())
            {
                return match env.frame.set_int(dst as u16, len) {
                    Ok(()) => 0,
                    Err(_) => {
                        env.resume_pc = Some(pc);
                        1
                    }
                };
            }
        }
        let Some(array_val) = jit_frame_value(env, array, pc) else {
            return 1;
        };
        let access = DexArrayLength {
            destination_register: dst as u16,
            array_register: array as u16,
            array: array_val,
        };
        match env.handler.array_length(access) {
            Ok(len) => match env.frame.set_int(dst as u16, len) {
                Ok(()) => 0,
                Err(_) => {
                    env.resume_pc = Some(pc);
                    1
                }
            },
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#APUT
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_aput(
    env: *mut std::ffi::c_void,
    array: u32,
    index: u32,
    src: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Some(index_i32) = jit_frame_int(env, index, pc) else {
            return 1;
        };
        if let (Some(array_id), Ok(idx)) = (
            env.frame.read_object_id(array as u16),
            usize::try_from(index_i32),
        ) {
            if let Some(int_val) = env.frame.read_int_if_int(src as u16) {
                if env
                    .handler
                    .program
                    .runtime
                    .heap
                    .borrow_mut()
                    .array_entries
                    .set_int_by_id(array_id, idx, int_val)
                {
                    env.invoked = 1;
                    return 0;
                }
            } else if let Some(long_val) = env.frame.read_long_if_long(src as u16) {
                if env
                    .handler
                    .program
                    .runtime
                    .heap
                    .borrow_mut()
                    .array_entries
                    .set_long_by_id(array_id, idx, long_val)
                {
                    env.invoked = 1;
                    return 0;
                }
            } else if let Some(obj_id) = env.frame.read_registered_object_id(src as u16) {
                if env
                    .handler
                    .program
                    .runtime
                    .heap
                    .borrow_mut()
                    .array_entries
                    .set_object_id_by_id(array_id, idx, obj_id)
                {
                    env.invoked = 1;
                    return 0;
                }
            } else if env.frame.is_null(src as u16) {
                if env
                    .handler
                    .program
                    .runtime
                    .heap
                    .borrow_mut()
                    .array_entries
                    .set_null_by_id(array_id, idx)
                {
                    env.invoked = 1;
                    return 0;
                }
            } else if let Some(value) = jit_frame_value(env, src, pc) {
                if env
                    .handler
                    .program
                    .runtime
                    .heap
                    .borrow_mut()
                    .array_entries
                    .set_value_by_id(array_id, idx, value)
                {
                    env.invoked = 1;
                    return 0;
                }
            } else {
                return 1;
            }
        }
        let Some(array_val) = jit_frame_value(env, array, pc) else {
            return 1;
        };
        let Some(value) = jit_frame_value(env, src, pc) else {
            return 1;
        };
        let write = DexArrayWrite {
            value_register: src as u16,
            array_register: array as u16,
            index_register: index as u16,
            value,
            array: array_val,
            index: index_i32,
        };
        match env.handler.write_array(write) {
            Ok(()) => {
                env.invoked = 1;
                0
            }
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#CHECK_CAST
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_check_cast(
    env: *mut std::ffi::c_void,
    reg: u32,
    type_index: u32,
    pc: u32,
    site: u32,
) -> i32 {
    with_jit_env(env, |env| {
        if let Ok(register) = u16::try_from(reg) {
            if let Ok(Some(src_desc)) = env.frame.value_class_descriptor(register) {
                let dex = env.handler.current_dex_file_index;
                let program = env.handler.program;
                if let Ok(target_desc) = program.type_descriptor_value(dex, type_index) {
                    if reference_descriptor(&target_desc) == Some(target_desc.as_ref())
                        && program.descriptor_matches_type(src_desc, &target_desc)
                    {
                        if let Some(object_id) = env.frame.read_object_id(register) {
                            if let Some(layout) = program
                                .runtime
                                .heap
                                .borrow()
                                .instance_fields
                                .header_layout(object_id)
                            {
                                jit_update_field_cache(env, site, layout, 0);
                            }
                        }
                        return 0;
                    }
                }
            }
        }
        let Some(value) = jit_frame_value(env, reg, pc) else {
            return 1;
        };
        let check = DexTypeCheck {
            type_index,
            register: reg as u16,
            value,
        };
        match env.handler.check_cast(check) {
            Ok(DexCheckCastResult::Success) => {
                if let Ok(register) = u16::try_from(reg) {
                    if let Some(object_id) = env.frame.read_object_id(register) {
                        if let Some(layout) = env
                            .handler
                            .program
                            .runtime
                            .heap
                            .borrow()
                            .instance_fields
                            .header_layout(object_id)
                        {
                            jit_update_field_cache(env, site, layout, 0);
                        }
                    }
                }
                0
            }
            Ok(DexCheckCastResult::Throw(_)) | Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art quick_trampoline_entrypoints.cc#artQuickResolutionTrampoline
// cite: art profiling_info.h#InlineCache
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_apply_invoke_result(
    env: &mut JitObjectEnv,
    packed_result: u32,
    pc: u32,
    outcome: Result<DexInvocationResult>,
) -> i32 {
    match outcome {
        Ok(DexInvocationResult::Void) => {
            env.last_result = None;
            0
        }
        Ok(DexInvocationResult::Value(value)) => {
            if (packed_result & 0x1_0000) != 0 {
                let dst = ((packed_result & 0xffff) >> 1) as u16;
                let wide = (packed_result & 1) != 0;
                let status = if wide {
                    DexPendingResult::from_value(value.clone()).write_wide_to_frame(env.frame, dst)
                } else {
                    env.frame.set_register_from_value(dst, &value)
                };
                match status {
                    Ok(()) => 0,
                    Err(_) if env.frame.is_direct_stack() => {
                        env.stop_result = Some(DexInvocationResult::Value(value));
                        env.stop_pc = pc;
                        3
                    }
                    Err(_) => {
                        env.resume_pc = Some(pc);
                        1
                    }
                }
            } else if packed_result != 0 {
                if env.frame.is_direct_stack() {
                    env.stop_result = Some(DexInvocationResult::Value(value));
                    env.stop_pc = pc;
                    3
                } else {
                    env.last_result = Some(DexPendingResult::from_value(value));
                    0
                }
            } else {
                env.last_result = None;
                0
            }
        }
        Ok(DexInvocationResult::RawValue(raw)) => {
            if (packed_result & 0x1_0000) != 0 {
                let dst = ((packed_result & 0xffff) >> 1) as u16;
                let wide = (packed_result & 1) != 0;
                if env.frame.is_direct_stack() {
                    let status = if wide {
                        raw.clone().write_wide_to_frame(env.frame, dst)
                    } else {
                        raw.clone().write_to_frame(env.frame, dst)
                    };
                    match status {
                        Ok(()) => 0,
                        Err(_) => {
                            env.stop_result = Some(DexInvocationResult::RawValue(raw));
                            env.stop_pc = pc;
                            3
                        }
                    }
                } else {
                    let status = if wide {
                        raw.write_wide_to_frame(env.frame, dst)
                    } else {
                        raw.write_to_frame(env.frame, dst)
                    };
                    match status {
                        Ok(()) => 0,
                        Err(_) => {
                            env.resume_pc = Some(pc);
                            1
                        }
                    }
                }
            } else if packed_result != 0 {
                if env.frame.is_direct_stack() {
                    env.stop_result = Some(DexInvocationResult::RawValue(raw));
                    env.stop_pc = pc;
                    3
                } else {
                    env.last_result = Some(raw);
                    0
                }
            } else {
                env.last_result = None;
                0
            }
        }
        Ok(stop @ (DexInvocationResult::Throw(_) | DexInvocationResult::Parked(_))) => {
            env.stop_result = Some(stop);
            env.stop_pc = pc;
            3
        }
        Err(error) => {
            env.hard_error = Some(error);
            3
        }
    }
}

// cite: art profiling_info.cc#GetInlineCache
// cite: art inliner.cc#TryInlineMonomorphicCall
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn pre_seed_invoke_caches_from_profile(
    program: &DexProgram,
    dex_file_index: usize,
    meta: &crate::jit::CompiledMeta,
) {
    let slots = &meta.invoke_caches;
    let targets = &meta.invoke_targets;
    for (site_idx, invoke) in meta.invokes.iter().enumerate() {
        if !matches!(
            invoke.kind,
            DexInvokeKind::Virtual | DexInvokeKind::Interface
        ) {
            continue;
        }
        let Some(slot_cell) = slots.get(site_idx) else {
            continue;
        };
        let Some(target_cell) = targets.get(site_idx) else {
            continue;
        };
        if unsafe { (*slot_cell.get()).entries[0].expected_layout != INVOKE_CACHE_EMPTY } {
            continue;
        }
        let method_key = method_cache_key(dex_file_index, invoke.method_index);
        let (receiver, resolved) = {
            let caches = program.caches.borrow();
            let Some(receiver) =
                caches
                    .profile
                    .monomorphic((dex_file_index, invoke.method_index, 0))
            else {
                continue;
            };
            let Some(resolved) = caches
                .virtual_resolved_methods
                .get(&method_key)
                .and_then(|by_recv| by_recv.get(receiver))
                .cloned()
            else {
                continue;
            };
            (receiver.to_owned(), resolved)
        };
        if resolved.encoded_method.code_offset == 0 || resolved.has_host_observer {
            continue;
        }
        let Ok(code) = program.code_item(&resolved) else {
            continue;
        };
        if code.jit_state.get() != JIT_STATE_COMPILED_OBJ
            || code.ins_size as usize != invoke.argument_registers.len()
        {
            continue;
        }
        let Some(first_param_reg) = code.registers_size.checked_sub(code.ins_size) else {
            continue;
        };
        let Some((compiled, callee_meta)) = code
            .jit_obj
            .borrow()
            .as_ref()
            .map(|(compiled, meta)| (*compiled, Rc::clone(meta)))
        else {
            continue;
        };
        let register_count = callee_meta.register_count.max(code.registers_size);
        let direct_safe = if register_count <= crate::jit::DIRECT_CALL_MAX_REGS
            && invoke.argument_registers.len() <= DIRECT_INVOKE_MAX_ARGS
        {
            callee_meta.direct_safe
        } else {
            0
        };
        let layout = program
            .runtime
            .heap
            .borrow_mut()
            .instance_fields
            .layout_index_for_class(&receiver);
        let callee_field_caches = callee_meta.field_caches_ptr();
        let callee_invoke_caches = callee_meta.invoke_caches_ptr();
        let entry = compiled.entry_ptr();
        let class_descriptor: Rc<str> = Rc::from(resolved.class_descriptor.as_str());
        let boxed = Box::new(JitInvokeCache {
            class_descriptor,
            resolved,
            code,
            compiled,
            meta: callee_meta,
            register_count,
            first_param_reg,
        });
        let target_ptr = (&*boxed as *const JitInvokeCache) as *const std::ffi::c_void;
        unsafe {
            (*target_cell.get())[0] = Some(boxed);
            (*slot_cell.get()).entries[0] = JitInvokeCacheTarget {
                expected_layout: layout,
                register_count,
                first_param_reg,
                direct_safe,
                _pad: [0; 7],
                entry,
                callee_field_caches,
                callee_invoke_caches,
                target: target_ptr,
            };
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_seed_invoke_cache(
    env: &JitObjectEnv,
    site_idx: usize,
    invoke: &crate::jit::CompiledInvoke,
    receiver_descriptor: Option<&str>,
    receiver_layout: Option<u32>,
) {
    let Some(slot_cell) = env.invoke_caches.get(site_idx) else {
        return;
    };
    let Some(target_cell) = env.invoke_targets.get(site_idx) else {
        return;
    };
    let program = env.handler.program;
    let dex = env.handler.current_dex_file_index;
    let method_key = method_cache_key(dex, invoke.method_index);
    let current_slot = unsafe { *slot_cell.get() };
    let primary_layout = current_slot.entries[0].expected_layout;
    if matches!(
        primary_layout,
        INVOKE_CACHE_NOOP_VOID | INVOKE_CACHE_NULL_ASSERT
    ) {
        return;
    }
    if primary_layout == INVOKE_CACHE_FAST_BUILTIN
        && matches!(invoke.kind, DexInvokeKind::Static | DexInvokeKind::Direct)
    {
        return;
    }

    let (resolved, expected_layout) = match invoke.kind {
        DexInvokeKind::Static | DexInvokeKind::Direct => {
            if unsafe { (*target_cell.get())[0].is_some() } {
                return;
            }
            let caches = program.caches.borrow();
            if let Some(Some(arg_index)) = caches.null_assert_args.get(&method_key).copied() {
                if arg_index < DIRECT_INVOKE_MAX_ARGS {
                    if let Ok(arg_index) = u16::try_from(arg_index) {
                        unsafe {
                            (*slot_cell.get()).entries[0] = JitInvokeCacheTarget {
                                expected_layout: INVOKE_CACHE_NULL_ASSERT,
                                first_param_reg: arg_index,
                                ..JitInvokeCacheTarget::empty()
                            };
                        }
                    }
                }
                return;
            }
            (
                caches.direct_resolved_methods.get(&method_key).cloned(),
                INVOKE_CACHE_DIRECT,
            )
        }
        DexInvokeKind::Virtual | DexInvokeKind::Interface => {
            let (Some(receiver), Some(layout)) = (receiver_descriptor, receiver_layout) else {
                if primary_layout == INVOKE_CACHE_EMPTY
                    && unsafe { (*target_cell.get())[0].is_none() }
                {
                    if let Ok(cached_fast) =
                        program.fast_builtin_for_method(dex, invoke.method_index)
                    {
                        match cached_fast {
                            fast_builtins::CachedFastBuiltin::NoopVoid => unsafe {
                                (*slot_cell.get()).entries[0] = JitInvokeCacheTarget {
                                    expected_layout: INVOKE_CACHE_NOOP_VOID,
                                    ..JitInvokeCacheTarget::empty()
                                };
                            },
                            fast_builtins::CachedFastBuiltin::Func(func) => unsafe {
                                (*slot_cell.get()).entries[0] = JitInvokeCacheTarget {
                                    expected_layout: INVOKE_CACHE_FAST_BUILTIN,
                                    target: func as *const std::ffi::c_void,
                                    ..JitInvokeCacheTarget::empty()
                                };
                            },
                            fast_builtins::CachedFastBuiltin::None => {}
                        }
                    }
                }
                return;
            };
            let targets = unsafe { &*target_cell.get() };
            if targets[0].is_some() && targets[1].is_some() {
                return;
            }
            if primary_layout == layout || current_slot.entries[1].expected_layout == layout {
                return;
            }
            (
                program
                    .caches
                    .borrow()
                    .virtual_resolved_methods
                    .get(&method_key)
                    .and_then(|by_receiver| by_receiver.get(receiver))
                    .cloned(),
                layout,
            )
        }
        DexInvokeKind::Super => {
            if unsafe { (*target_cell.get())[0].is_some() } {
                return;
            }
            (
                program
                    .caches
                    .borrow()
                    .super_resolved_methods
                    .get(&method_key)
                    .cloned(),
                INVOKE_CACHE_DIRECT,
            )
        }
    };
    let Some(resolved) = resolved else {
        if primary_layout == INVOKE_CACHE_EMPTY && unsafe { (*target_cell.get())[0].is_none() } {
            if let Ok(cached_fast) = program.fast_builtin_for_method(dex, invoke.method_index) {
                match cached_fast {
                    fast_builtins::CachedFastBuiltin::NoopVoid => unsafe {
                        (*slot_cell.get()).entries[0] = JitInvokeCacheTarget {
                            expected_layout: INVOKE_CACHE_NOOP_VOID,
                            ..JitInvokeCacheTarget::empty()
                        };
                    },
                    fast_builtins::CachedFastBuiltin::Func(func) => unsafe {
                        (*slot_cell.get()).entries[0] = JitInvokeCacheTarget {
                            expected_layout: INVOKE_CACHE_FAST_BUILTIN,
                            target: func as *const std::ffi::c_void,
                            ..JitInvokeCacheTarget::empty()
                        };
                    },
                    fast_builtins::CachedFastBuiltin::None => {}
                }
            }
        }
        return;
    };
    if resolved.encoded_method.code_offset == 0 || resolved.has_host_observer {
        return;
    }
    let Ok(code) = program.code_item(&resolved) else {
        return;
    };
    if code.jit_state.get() != JIT_STATE_COMPILED_OBJ {
        return;
    }
    let Some((compiled, meta)) = code
        .jit_obj
        .borrow()
        .as_ref()
        .map(|(compiled, meta)| (*compiled, Rc::clone(meta)))
    else {
        return;
    };
    if code.ins_size as usize != invoke.argument_registers.len() {
        return;
    }
    let Some(first_param_reg) = code.registers_size.checked_sub(code.ins_size) else {
        return;
    };
    let register_count = meta.register_count.max(code.registers_size);
    let callee_field_caches = meta.field_caches_ptr();
    let callee_invoke_caches = meta.invoke_caches_ptr();
    let direct_safe = if register_count <= crate::jit::DIRECT_CALL_MAX_REGS
        && invoke.argument_registers.len() <= DIRECT_INVOKE_MAX_ARGS
    {
        meta.direct_safe
    } else {
        0
    };
    let entry = compiled.entry_ptr();
    let class_descriptor: Rc<str> = Rc::from(resolved.class_descriptor.as_str());
    let boxed = Box::new(JitInvokeCache {
        class_descriptor,
        resolved,
        code,
        compiled,
        meta,
        register_count,
        first_param_reg,
    });
    let target_ptr = (&*boxed as *const JitInvokeCache) as *const std::ffi::c_void;
    let cache_entry = JitInvokeCacheTarget {
        expected_layout,
        register_count,
        first_param_reg,
        direct_safe,
        _pad: [0; 7],
        entry,
        callee_field_caches,
        callee_invoke_caches,
        target: target_ptr,
    };
    unsafe {
        let targets = &mut *target_cell.get();
        if targets[0].is_none() {
            targets[0] = Some(boxed);
            (*slot_cell.get()).entries[0] = cache_entry;
        } else if targets[1].is_none() && expected_layout != INVOKE_CACHE_DIRECT {
            targets[1] = Some(boxed);
            (*slot_cell.get()).entries[1] = cache_entry;
        }
    }
}

// cite: art quick_trampoline_entrypoints.cc#artQuickResolutionTrampoline
// cite: art profiling_info.h#InlineCache
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_invoke(
    env: *mut std::ffi::c_void,
    site: u32,
    packed_result: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let site_idx = site as usize;
        let Some(invoke) = env.invokes.get(site_idx) else {
            env.invoked = 1;
            env.resume_pc = Some(site);
            return 1;
        };
        let pc = invoke.pc;
        env.invoked = 1;

        static DIAGNOSTIC_TRACING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let diagnostic_tracing = *DIAGNOSTIC_TRACING.get_or_init(|| {
            method_wall_histogram_enabled()
                || method_count_histogram_enabled()
                || cached_env_flag(&DEX_TRACE, "AESOP_FENESTRA_DEX_TRACE")
                || method_trace_prefixes().is_some()
                || jit_cgdiff_enabled()
        });

        if !diagnostic_tracing && env.handler.depth + 1 <= MAX_INVOCATION_DEPTH {
            let program = env.handler.program;
            if let Some(cell) = env.invoke_caches.get(site_idx) {
                let slot = unsafe { *cell.get() };
                let primary = slot.entries[0];
                match primary.expected_layout {
                    INVOKE_CACHE_NOOP_VOID => {
                        env.last_result = None;
                        return 0;
                    }
                    INVOKE_CACHE_NULL_ASSERT => {
                        if let Some(&arg_reg) = invoke
                            .argument_registers
                            .get(usize::from(primary.first_param_reg))
                        {
                            if env.frame.is_non_null_reference(arg_reg) {
                                env.last_result = None;
                                return 0;
                            }
                        }
                    }
                    INVOKE_CACHE_FAST_BUILTIN => {
                        if !primary.target.is_null() {
                            let func: fast_builtins::FastFrameBuiltinFn =
                                unsafe { std::mem::transmute(primary.target) };
                            match func(
                                env.handler,
                                env.frame,
                                &invoke.argument_registers,
                                invoke.kind,
                            ) {
                                Ok(Some(res)) => {
                                    return jit_apply_invoke_result(
                                        env,
                                        packed_result,
                                        pc,
                                        Ok(res),
                                    );
                                }
                                Ok(None) => {}
                                Err(err) => {
                                    return jit_apply_invoke_result(
                                        env,
                                        packed_result,
                                        pc,
                                        Err(err),
                                    );
                                }
                            }
                        }
                    }
                    INVOKE_CACHE_EMPTY => {}
                    _ => {
                        let cached_hit = if primary.target.is_null() {
                            None
                        } else if primary.expected_layout == INVOKE_CACHE_DIRECT {
                            Some(unsafe { &*(primary.target as *const JitInvokeCache) })
                        } else {
                            invoke.argument_registers.first().and_then(|&arg0| {
                                let obj_slot =
                                    object_slot(env.frame.read_registered_object_id(arg0)?);
                                let view = unsafe { &*program.jit_heap_view.get() };
                                if obj_slot >= view.objects_len {
                                    return None;
                                }
                                let actual_layout =
                                    unsafe { (*view.objects_ptr.add(obj_slot)).layout };
                                if actual_layout == primary.expected_layout {
                                    return Some(unsafe {
                                        &*(primary.target as *const JitInvokeCache)
                                    });
                                }
                                let secondary = slot.entries[1];
                                if actual_layout == secondary.expected_layout
                                    && !secondary.target.is_null()
                                {
                                    return Some(unsafe {
                                        &*(secondary.target as *const JitInvokeCache)
                                    });
                                }
                                None
                            })
                        };
                        if let Some(cached) = cached_hit {
                            let compiled = cached.compiled;
                            let meta = &cached.meta;
                            {
                                if let Ok(mut callee_frame) = DexFrame::new_zeroed_from_registers(
                                    cached.first_param_reg,
                                    cached.register_count,
                                    env.frame,
                                    &invoke.argument_registers,
                                ) {
                                    let mut callee_handler = DexRunInvocationHandler {
                                        program,
                                        current_dex_file_index: cached.resolved.dex_file_index,
                                        current_class_descriptor: Some(Rc::clone(
                                            &cached.class_descriptor,
                                        )),
                                        depth: env.handler.depth + 1,
                                    };
                                    let heap_ptr = program.jit_heap_view_ptr();
                                    let field_caches_ptr = meta.field_caches_ptr();
                                    let invoke_caches_ptr = meta.invoke_caches_ptr();
                                    let (tags_ptr, words_ptr) = callee_frame.raw_parts_mut();
                                    let mut callee_env = JitObjectEnv {
                                        invoked: 0,
                                        is_direct: 0,
                                        direct_depth: 0,
                                        _pad: 0,
                                        frame: &mut callee_frame,
                                        handler: &mut callee_handler,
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
                                        code: &cached.code.code,
                                    };
                                    let status = unsafe {
                                        compiled.call_direct(
                                            &mut callee_env as *mut JitObjectEnv
                                                as *mut std::ffi::c_void,
                                            tags_ptr,
                                            words_ptr,
                                            heap_ptr,
                                            field_caches_ptr,
                                            invoke_caches_ptr,
                                        )
                                    };
                                    let JitObjectEnv {
                                        outcome,
                                        resume_pc,
                                        stop_result,
                                        stop_pc,
                                        hard_error,
                                        invoked: callee_invoked,
                                        ..
                                    } = callee_env;
                                    if hard_error.is_none() {
                                        if status == crate::jit::JIT_STATUS_RETURN_VOID {
                                            env.last_result = None;
                                            return 0;
                                        }
                                        if (status >> 16) == crate::jit::JIT_STATUS_RETURN_PRIM_TAG
                                        {
                                            let src_reg = (status & 0xffff) as u16;
                                            if (packed_result & 0x1_0000) != 0 {
                                                let dst = ((packed_result & 0xffff) >> 1) as u16;
                                                let wide = (packed_result & 1) != 0;
                                                if callee_frame.copy_return_primitive_to(
                                                    src_reg, env.frame, dst, wide,
                                                ) {
                                                    return 0;
                                                }
                                            } else if packed_result == 0 {
                                                env.last_result = None;
                                                return 0;
                                            } else if let Some(exec_res) =
                                                callee_frame.read_return_primitive(src_reg)
                                            {
                                                return jit_apply_invoke_result(
                                                    env,
                                                    packed_result,
                                                    pc,
                                                    Ok(invocation_result_from_execution(exec_res)),
                                                );
                                            }
                                        } else if (status >> 16)
                                            == crate::jit::JIT_STATUS_RETURN_OBJ_TAG
                                        {
                                            let src_reg = (status & 0xffff) as u16;
                                            if (packed_result & 0x1_0000) != 0
                                                && (packed_result & 1) == 0
                                            {
                                                let dst = ((packed_result & 0xffff) >> 1) as u16;
                                                if env
                                                    .frame
                                                    .copy_register_from_frame(
                                                        dst,
                                                        &callee_frame,
                                                        src_reg,
                                                    )
                                                    .is_ok()
                                                {
                                                    return 0;
                                                }
                                            } else if packed_result == 0 {
                                                env.last_result = None;
                                                return 0;
                                            }
                                            let value = callee_frame
                                                .read_value(src_reg)
                                                .unwrap_or(DexValue::Null);
                                            return jit_apply_invoke_result(
                                                env,
                                                packed_result,
                                                pc,
                                                Ok(DexInvocationResult::Value(value)),
                                            );
                                        }
                                    }
                                    let finished = program.finish_compiled_object_frame(
                                        &cached.resolved,
                                        &cached.code,
                                        &callee_frame,
                                        meta,
                                        &mut callee_handler,
                                        status,
                                        outcome,
                                        resume_pc,
                                        stop_result,
                                        stop_pc,
                                        hard_error,
                                        callee_invoked != 0,
                                        None,
                                    );
                                    if let Some(exec_result) = finished {
                                        let inv_result = exec_result
                                            .map(invocation_result_from_execution)
                                            .map_err(|error| {
                                                method_execution_error(&cached.resolved, error)
                                            });
                                        return jit_apply_invoke_result(
                                            env,
                                            packed_result,
                                            pc,
                                            inv_result,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let (receiver_descriptor, receiver_layout) = if matches!(
            invoke.kind,
            DexInvokeKind::Virtual | DexInvokeKind::Interface
        ) {
            let arg0 = invoke.argument_registers.first().copied();
            let desc = arg0.and_then(|reg| {
                env.frame
                    .object_class_descriptor(reg)
                    .ok()
                    .flatten()
                    .map(str::to_owned)
            });
            let layout = arg0.and_then(|reg| {
                let obj_id = env.frame.read_registered_object_id(reg)?;
                env.handler
                    .program
                    .runtime
                    .heap
                    .borrow()
                    .instance_fields
                    .header_layout(obj_id)
            });
            (desc, layout)
        } else {
            (None, None)
        };

        let saved_class = invoke
            .declaring_class_descriptor
            .as_ref()
            .map(|descriptor| {
                std::mem::replace(
                    &mut env.handler.current_class_descriptor,
                    Some(Rc::clone(descriptor)),
                )
            });
        let frame_invocation = DexInvocationFrame::new(
            invoke.kind,
            invoke.range,
            invoke.method_index,
            invoke.argument_registers.clone(),
            env.frame,
        );
        let outcome = env
            .handler
            .invoke_from_frame(frame_invocation)
            .map(|result| {
                let receiver_register = invoke.argument_registers.first().copied();
                env.frame
                    .finish_string_constructor(invoke.kind, receiver_register, result)
            });
        if let Some(previous) = saved_class {
            env.handler.current_class_descriptor = previous;
        }
        let status = jit_apply_invoke_result(env, packed_result, pc, outcome);
        if status == 0 && !diagnostic_tracing {
            jit_seed_invoke_cache(
                env,
                site_idx,
                invoke,
                receiver_descriptor.as_deref(),
                receiver_layout,
            );
        }
        status
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_move_result(
    env: *mut std::ffi::c_void,
    dst: u32,
    wide: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Some(result) = env.last_result.take() else {
            env.resume_pc = Some(pc);
            return 1;
        };
        let Some(register) = jit_register(dst, env, pc) else {
            return 1;
        };
        let status = if wide != 0 {
            result.write_wide_to_frame(env.frame, register)
        } else {
            result.write_to_frame(env.frame, register)
        };
        match status {
            Ok(()) => 0,
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_return_int(env: *mut std::ffi::c_void, src: u32, pc: u32) -> i32 {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    match jit_frame_value(env, src, pc) {
        Some(DexValue::Int(value)) => {
            env.outcome = Some(DexExecutionResult::Int(value));
            0
        }
        Some(DexValue::Float(value)) => {
            env.outcome = Some(DexExecutionResult::Value(DexValue::Float(value)));
            0
        }
        Some(DexValue::Long(value)) => {
            env.outcome = Some(DexExecutionResult::Value(DexValue::Long(value)));
            0
        }
        _ => {
            env.resume_pc = Some(pc);
            1
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_get_long(
    env: *mut std::ffi::c_void,
    reg: u32,
    pc: u32,
    status: *mut i32,
) -> i64 {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    let Some(register) = jit_register(reg, env, pc) else {
        unsafe { *status = 1 };
        return 0;
    };
    match env.frame.read_long(register) {
        Ok(value) => {
            unsafe { *status = 0 };
            value
        }
        Err(_) => {
            env.resume_pc = Some(pc);
            unsafe { *status = 1 };
            0
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_set_long(env: *mut std::ffi::c_void, reg: u32, val: i64) {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    if let Ok(register) = u16::try_from(reg) {
        let _ = env.frame.set_long_pair(register, val);
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_get_float_bits(
    env: *mut std::ffi::c_void,
    reg: u32,
    pc: u32,
) -> i64 {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    match jit_frame_value(env, reg, pc) {
        Some(DexValue::Float(value)) => i64::from(value.to_bits()),
        Some(DexValue::Int(value)) => i64::from(value as u32),
        _ => {
            env.resume_pc = Some(pc);
            1i64 << 32
        }
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_set_float_bits(env: *mut std::ffi::c_void, reg: u32, bits: i32) {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    if let Ok(register) = u16::try_from(reg) {
        let _ = env.frame.set_float(register, f32::from_bits(bits as u32));
    }
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_return_void(env: *mut std::ffi::c_void) {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    env.outcome = Some(DexExecutionResult::Void);
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) fn jit_store_or_bail(env: &mut JitObjectEnv, dst: u32, value: DexValue, pc: u32) -> i32 {
    jit_store_value(env, dst, value, pc)
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_new_instance(
    env: *mut std::ffi::c_void,
    dst: u32,
    type_index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        env.invoked = 1;
        let dex = env.handler.current_dex_file_index;
        let Ok(dst_reg) = u16::try_from(dst) else {
            env.resume_pc = Some(pc);
            return 1;
        };
        match env.handler.program.type_layout_index(dex, type_index) {
            Ok(layout) => {
                let id = env.handler.program.allocate_object_id_by_layout(layout);
                if env.frame.set_object_id(dst_reg, id).is_ok() {
                    0
                } else {
                    env.resume_pc = Some(pc);
                    1
                }
            }
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

// cite: art interpreter_switch_impl-inl.h#NEW_ARRAY
#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_new_array(
    env: *mut std::ffi::c_void,
    dst: u32,
    size: u32,
    type_index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        let Some(length) = jit_frame_int(env, size, pc) else {
            return 1;
        };
        env.invoked = 1;
        match env.handler.allocate_array(dex_interpreter::DexNewArray {
            type_index,
            destination_register: dst as u16,
            size_register: size as u16,
            size: length,
        }) {
            Ok(value) => jit_store_or_bail(env, dst, value, pc),
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_const_string(
    env: *mut std::ffi::c_void,
    dst: u32,
    string_index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        match env.handler.load_string(dex_interpreter::DexStringAccess {
            string_index,
            destination_register: dst as u16,
        }) {
            Ok(value) => jit_store_or_bail(env, dst, value, pc),
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_const_class(
    env: *mut std::ffi::c_void,
    dst: u32,
    type_index: u32,
    pc: u32,
) -> i32 {
    with_jit_env(env, |env| {
        env.invoked = 1;
        match env.handler.load_class(dex_interpreter::DexClassAccess {
            type_index,
            destination_register: dst as u16,
        }) {
            Ok(value) => jit_store_or_bail(env, dst, value, pc),
            Err(_) => {
                env.resume_pc = Some(pc);
                1
            }
        }
    })
}

#[cfg(all(feature = "jit", not(target_family = "wasm")))]
pub(super) extern "C" fn jit_rt_return_object(env: *mut std::ffi::c_void, src: u32) {
    let env = unsafe { &mut *(env as *mut JitObjectEnv) };
    let value = u16::try_from(src)
        .ok()
        .and_then(|src| env.frame.read_value(src).ok())
        .unwrap_or(DexValue::Null);
    env.outcome = Some(DexExecutionResult::Value(value));
}
