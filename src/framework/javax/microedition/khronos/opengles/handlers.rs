use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::opengl::gles20::{arg_f32, read_nio_bytes};
use crate::framework::FrameworkCall;
use crate::gles2::context::{GL_TEXTURE_2D, MAX_TEXTURE_UNITS, MAX_VERTEX_ATTRIBS};
use crate::gles2::gles1::{
    GL_COLOR_ARRAY, GL_NORMAL_ARRAY, GL_TEXTURE_COORD_ARRAY, GL_VERTEX_ARRAY,
};

const GL_VENDOR: i32 = 0x1F00;
const GL_RENDERER: i32 = 0x1F01;
const GL_VERSION: i32 = 0x1F02;
const GL_EXTENSIONS: i32 = 0x1F03;
const GL_MAX_TEXTURE_SIZE: i32 = 0x0D33;

pub(super) fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_matrix_mode(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .matrix_mode(*mode as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_load_identity(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    call.gles_mut().active_context_mut().gles1.load_identity();
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_push_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    call.gles_mut().active_context_mut().gles1.push_matrix();
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_pop_matrix(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    call.gles_mut().active_context_mut().gles1.pop_matrix();
    Ok(Some(DexExecutionResult::Void))
}

fn read_mat4_from_array(
    call: &FrameworkCall<'_>,
    arr: &DexValue,
    offset: i32,
) -> Option<[f32; 16]> {
    let off = usize::try_from(offset).ok()?;
    let mut m = [0.0f32; 16];
    for (i, slot) in m.iter_mut().enumerate() {
        *slot = call
            .vm()
            .array_get(arr, off + i)
            .and_then(|v| arg_f32(&v))
            .unwrap_or(0.0);
    }
    Some(m)
}

fn read_mat4_from_buffer(call: &FrameworkCall<'_>, buf: &DexValue) -> Option<[f32; 16]> {
    let bytes = read_nio_bytes(call, buf, Some(64))?;
    if bytes.len() < 64 {
        return None;
    }
    let mut m = [0.0f32; 16];
    for (i, slot) in m.iter_mut().enumerate() {
        let base = i * 4;
        *slot = f32::from_le_bytes([
            bytes[base],
            bytes[base + 1],
            bytes[base + 2],
            bytes[base + 3],
        ]);
    }
    Some(m)
}

pub(super) fn gl_load_matrixf_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, arr, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let Some(m) = read_mat4_from_array(call, arr, *offset) else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1.load_matrixf(m);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_load_matrixf_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, buf]) = call.args() else {
        return Ok(None);
    };
    if let Some(m) = read_mat4_from_buffer(call, buf) {
        call.gles_mut().active_context_mut().gles1.load_matrixf(m);
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_mult_matrixf_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, arr, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let Some(m) = read_mat4_from_array(call, arr, *offset) else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1.mult_matrixf(m);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_mult_matrixf_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, buf]) = call.args() else {
        return Ok(None);
    };
    if let Some(m) = read_mat4_from_buffer(call, buf) {
        call.gles_mut().active_context_mut().gles1.mult_matrixf(m);
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_translatef(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, xv, yv, zv]) = call.args() else {
        return Ok(None);
    };
    let (Some(x), Some(y), Some(z)) = (arg_f32(xv), arg_f32(yv), arg_f32(zv)) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .translatef(x, y, z);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_rotatef(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, av, xv, yv, zv]) = call.args() else {
        return Ok(None);
    };
    let (Some(a), Some(x), Some(y), Some(z)) = (arg_f32(av), arg_f32(xv), arg_f32(yv), arg_f32(zv))
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .rotatef(a, x, y, z);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_scalef(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, xv, yv, zv]) = call.args() else {
        return Ok(None);
    };
    let (Some(x), Some(y), Some(z)) = (arg_f32(xv), arg_f32(yv), arg_f32(zv)) else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1.scalef(x, y, z);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_orthof(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, lv, rv, bv, tv, nv, fv]) = call.args() else {
        return Ok(None);
    };
    let (Some(l), Some(r), Some(b), Some(t), Some(n), Some(f)) = (
        arg_f32(lv),
        arg_f32(rv),
        arg_f32(bv),
        arg_f32(tv),
        arg_f32(nv),
        arg_f32(fv),
    ) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .orthof(l, r, b, t, n, f);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_frustumf(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, lv, rv, bv, tv, nv, fv]) = call.args() else {
        return Ok(None);
    };
    let (Some(l), Some(r), Some(b), Some(t), Some(n), Some(f)) = (
        arg_f32(lv),
        arg_f32(rv),
        arg_f32(bv),
        arg_f32(tv),
        arg_f32(nv),
        arg_f32(fv),
    ) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .frustumf(l, r, b, t, n, f);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_viewport(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(x), DexValue::Int(y), DexValue::Int(w), DexValue::Int(h)]) =
        call.args()
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .viewport(*x, *y, *w, *h);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_scissor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(x), DexValue::Int(y), DexValue::Int(w), DexValue::Int(h)]) =
        call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().scissor(*x, *y, *w, *h);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_clear_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, rv, gv, bv, av]) = call.args() else {
        return Ok(None);
    };
    let (Some(r), Some(g), Some(b), Some(a)) = (arg_f32(rv), arg_f32(gv), arg_f32(bv), arg_f32(av))
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_clear_color(r, g, b, a);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_clear_depthf(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, dv]) = call.args() else {
        return Ok(None);
    };
    let Some(d) = arg_f32(dv) else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().clear_depthf(d);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(mask)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().clear(*mask as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_enable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    let cap = *cap as u32;
    let mut gles = call.gles_mut();
    let ctx = gles.active_context_mut();
    if cap == GL_TEXTURE_2D {
        ctx.gles1.texture_2d_enabled = true;
    } else {
        ctx.set_capability(cap, true);
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_disable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    let cap = *cap as u32;
    let mut gles = call.gles_mut();
    let ctx = gles.active_context_mut();
    if cap == GL_TEXTURE_2D {
        ctx.gles1.texture_2d_enabled = false;
    } else {
        ctx.set_capability(cap, false);
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_front_face(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .front_face(*mode as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_cull_face(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().cull_face(*mode as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_depth_func(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(func)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .depth_func(*func as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_depth_mask(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(flag)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().depth_mask(*flag != 0);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_depth_rangef(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, nv, fv]) = call.args() else {
        return Ok(None);
    };
    let (Some(n), Some(f)) = (arg_f32(nv), arg_f32(fv)) else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().depth_rangef(n, f);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_blend_func(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(s), DexValue::Int(d)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .blend_func(*s as u32, *d as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_color_4f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, rv, gv, bv, av]) = call.args() else {
        return Ok(None);
    };
    let (Some(r), Some(g), Some(b), Some(a)) = (arg_f32(rv), arg_f32(gv), arg_f32(bv), arg_f32(av))
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1.current_color = [r, g, b, a];
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glAlphaFunc, glAlphaFuncx
pub(super) fn gl_alpha_func(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(func), ref_val]) = call.args() else {
        return Ok(None);
    };
    let Some(reference) = arg_f32(ref_val) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .alpha_func(*func as u32, reference);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_alpha_func_x(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(func), DexValue::Int(ref_fixed)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .alpha_func(*func as u32, (*ref_fixed as f32) / 65536.0);
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glTexEnvf, glTexEnvx, glTexEnvi
pub(super) fn gl_tex_env_f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(pname), param]) = call.args() else {
        return Ok(None);
    };
    let Some(val) = arg_f32(param) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .tex_env(*target as u32, *pname as u32, val as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_tex_env_i(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(pname), DexValue::Int(param)]) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1.tex_env(
        *target as u32,
        *pname as u32,
        *param as u32,
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(name)]) = call.args() else {
        return Ok(None);
    };
    let value = match *name {
        GL_VENDOR => "Aesop Fenestra",
        GL_RENDERER => "Aesop Fenestra Software GLES 1.1",
        GL_VERSION => "OpenGL ES-CM 1.1",
        GL_EXTENSIONS => "GL_OES_vertex_buffer_object",
        _ => "",
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        value,
    )))))
}

pub(super) fn gl_get_error(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let mut gles = call.gles_mut();
    let ctx = gles.active_context_mut();
    let err = ctx.last_error;
    ctx.last_error = 0;
    Ok(Some(DexExecutionResult::Int(err as i32)))
}

pub(super) fn gl_get_integerv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(pname), params, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let Ok(off) = usize::try_from(*offset) else {
        return Ok(None);
    };
    let val = match *pname {
        GL_MAX_TEXTURE_SIZE => 4096,
        0x8869 => MAX_VERTEX_ATTRIBS as i32,
        0x8872 => MAX_TEXTURE_UNITS as i32,
        _ => 0,
    };
    if call.vm().array_len(params).is_some_and(|len| off < len) {
        call.vm().array_set(params, off, DexValue::Int(val));
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_gen_textures(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(n), textures, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(count), Ok(off)) = (usize::try_from(*n), usize::try_from(*offset)) else {
        return Ok(None);
    };
    let ids = call.gles_mut().active_context_mut().gen_textures(count);
    let len = call.vm().array_len(textures).unwrap_or(0);
    for (i, id) in ids.into_iter().enumerate() {
        if off + i < len {
            call.vm()
                .array_set(textures, off + i, DexValue::Int(id as i32));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_delete_textures(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(n), textures, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(count), Ok(off)) = (usize::try_from(*n), usize::try_from(*offset)) else {
        return Ok(None);
    };
    let mut ids = Vec::with_capacity(count);
    for i in 0..count {
        if let Some(DexValue::Int(id)) = call.vm().array_get(textures, off + i) {
            ids.push(id as u32);
        }
    }
    call.gles_mut().active_context_mut().delete_textures(&ids);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_active_texture(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(unit)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .active_texture(*unit as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_bind_texture(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(texture)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .bind_texture(*target as u32, *texture as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_tex_parameterf(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(pname), param]) = call.args() else {
        return Ok(None);
    };
    let Some(val) = arg_f32(param) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .tex_parameter(*target as u32, *pname as u32, val as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_tex_parameteri(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(pname), DexValue::Int(param)]) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().tex_parameter(
        *target as u32,
        *pname as u32,
        *param as u32,
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_pixel_storei(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(pname), DexValue::Int(param)]) = call.args() else {
        return Ok(None);
    };
    if *pname == 0x0CF5 && matches!(*param, 1 | 2 | 4 | 8) {
        call.gles_mut().active_context_mut().unpack_alignment = *param as u32;
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_tex_image_2d(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [_, DexValue::Int(target), DexValue::Int(_level), DexValue::Int(_internal_format), DexValue::Int(width), DexValue::Int(height), DexValue::Int(_border), DexValue::Int(format), DexValue::Int(pixel_type), pixels],
    ) = call.args()
    else {
        return Ok(None);
    };
    let bytes = read_nio_bytes(call, pixels, None);
    call.gles_mut().active_context_mut().tex_image_2d(
        *target as u32,
        (*width).max(0) as u32,
        (*height).max(0) as u32,
        *format as u32,
        *pixel_type as u32,
        bytes.as_deref(),
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_tex_sub_image_2d(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(
        [_, DexValue::Int(target), DexValue::Int(_level), DexValue::Int(xoffset), DexValue::Int(yoffset), DexValue::Int(width), DexValue::Int(height), DexValue::Int(format), DexValue::Int(pixel_type), pixels],
    ) = call.args()
    else {
        return Ok(None);
    };
    if let Some(bytes) = read_nio_bytes(call, pixels, None) {
        call.gles_mut().active_context_mut().tex_sub_image_2d(
            *target as u32,
            (*xoffset).max(0) as u32,
            (*yoffset).max(0) as u32,
            (*width).max(0) as u32,
            (*height).max(0) as u32,
            *format as u32,
            *pixel_type as u32,
            &bytes,
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_enable_client_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(array)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .set_client_state(*array as u32, true);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_disable_client_state(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(array)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .gles1
        .set_client_state(*array as u32, false);
    Ok(Some(DexExecutionResult::Void))
}

fn set_pointer_buffer(
    call: &mut FrameworkCall<'_>,
    which: u32,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(size), DexValue::Int(data_type), DexValue::Int(stride), buf]) =
        call.args()
    else {
        return Ok(None);
    };
    let bytes = read_nio_bytes(call, buf, None).unwrap_or_default();
    call.gles_mut()
        .active_context_mut()
        .gles1_set_pointer_buffer(
            which,
            (*size).max(0) as usize,
            *data_type as u32,
            (*stride).max(0) as usize,
            bytes,
        );
    Ok(Some(DexExecutionResult::Void))
}

fn set_pointer_vbo(call: &mut FrameworkCall<'_>, which: u32) -> Result<Option<DexExecutionResult>> {
    let Some(
        [_, DexValue::Int(size), DexValue::Int(data_type), DexValue::Int(stride), DexValue::Int(offset)],
    ) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1_set_pointer_vbo(
        which,
        (*size).max(0) as usize,
        *data_type as u32,
        (*stride).max(0) as usize,
        (*offset).max(0) as usize,
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_vertex_pointer_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_pointer_buffer(call, GL_VERTEX_ARRAY)
}

pub(super) fn gl_vertex_pointer_vbo(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_pointer_vbo(call, GL_VERTEX_ARRAY)
}

pub(super) fn gl_tex_coord_pointer_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_pointer_buffer(call, GL_TEXTURE_COORD_ARRAY)
}

pub(super) fn gl_tex_coord_pointer_vbo(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_pointer_vbo(call, GL_TEXTURE_COORD_ARRAY)
}

pub(super) fn gl_color_pointer_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_pointer_buffer(call, GL_COLOR_ARRAY)
}

pub(super) fn gl_color_pointer_vbo(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    set_pointer_vbo(call, GL_COLOR_ARRAY)
}

pub(super) fn gl_normal_pointer_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(data_type), DexValue::Int(stride), buf]) = call.args() else {
        return Ok(None);
    };
    let bytes = read_nio_bytes(call, buf, None).unwrap_or_default();
    call.gles_mut()
        .active_context_mut()
        .gles1_set_pointer_buffer(
            GL_NORMAL_ARRAY,
            3,
            *data_type as u32,
            (*stride).max(0) as usize,
            bytes,
        );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_normal_pointer_vbo(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(data_type), DexValue::Int(stride), DexValue::Int(offset)]) =
        call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1_set_pointer_vbo(
        GL_NORMAL_ARRAY,
        3,
        *data_type as u32,
        (*stride).max(0) as usize,
        (*offset).max(0) as usize,
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_draw_arrays(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(mode), DexValue::Int(first), DexValue::Int(count)]) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1_draw_arrays(
        *mode as u32,
        (*first).max(0) as usize,
        (*count).max(0) as usize,
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_draw_elements_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(mode), DexValue::Int(count), DexValue::Int(index_type), indices]) =
        call.args()
    else {
        return Ok(None);
    };
    let bytes = read_nio_bytes(call, indices, None);
    call.gles_mut().active_context_mut().gles1_draw_elements(
        *mode as u32,
        (*count).max(0) as usize,
        *index_type as u32,
        0,
        bytes.as_deref(),
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_draw_elements_vbo(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(
        [_, DexValue::Int(mode), DexValue::Int(count), DexValue::Int(index_type), DexValue::Int(offset)],
    ) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().gles1_draw_elements(
        *mode as u32,
        (*count).max(0) as usize,
        *index_type as u32,
        (*offset).max(0) as usize,
        None,
    );
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_gen_buffers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(n), buffers, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(count), Ok(off)) = (usize::try_from(*n), usize::try_from(*offset)) else {
        return Ok(None);
    };
    let ids = call.gles_mut().active_context_mut().gen_buffers(count);
    let len = call.vm().array_len(buffers).unwrap_or(0);
    for (i, id) in ids.into_iter().enumerate() {
        if off + i < len {
            call.vm()
                .array_set(buffers, off + i, DexValue::Int(id as i32));
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_delete_buffers(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(n), buffers, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let (Ok(count), Ok(off)) = (usize::try_from(*n), usize::try_from(*offset)) else {
        return Ok(None);
    };
    let mut ids = Vec::with_capacity(count);
    for i in 0..count {
        if let Some(DexValue::Int(id)) = call.vm().array_get(buffers, off + i) {
            ids.push(id as u32);
        }
    }
    call.gles_mut().active_context_mut().delete_buffers(&ids);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_bind_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(buffer)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .bind_buffer(*target as u32, *buffer as u32);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_buffer_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(size), data_buf, DexValue::Int(_usage)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Ok(byte_size) = usize::try_from(*size) else {
        return Ok(None);
    };
    let bytes = read_nio_bytes(call, data_buf, Some(byte_size));
    call.gles_mut()
        .active_context_mut()
        .buffer_data(*target as u32, byte_size, bytes);
    Ok(Some(DexExecutionResult::Void))
}

pub(super) fn gl_buffer_sub_data(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([_, DexValue::Int(target), DexValue::Int(offset), DexValue::Int(size), data_buf]) =
        call.args()
    else {
        return Ok(None);
    };
    let (Ok(off), Ok(byte_size)) = (usize::try_from(*offset), usize::try_from(*size)) else {
        return Ok(None);
    };
    if let Some(bytes) = read_nio_bytes(call, data_buf, Some(byte_size)) {
        call.gles_mut()
            .active_context_mut()
            .buffer_sub_data(*target as u32, off, &bytes);
    }
    Ok(Some(DexExecutionResult::Void))
}
