use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};
use crate::gles2::context::{MAX_TEXTURE_UNITS, MAX_VERTEX_ATTRIBS};
use crate::gles2::glsl::GlslVal;

const GL_FUNC_ADD: i32 = 0x8006;
const GL_VENDOR: i32 = 0x1F00;
const GL_RENDERER: i32 = 0x1F01;
const GL_VERSION: i32 = 0x1F02;
const GL_EXTENSIONS: i32 = 0x1F03;
const GL_MAX_TEXTURE_SIZE: i32 = 0x0D33;
const GL_MAX_VERTEX_ATTRIBS: i32 = 0x8869;
const GL_MAX_TEXTURE_IMAGE_UNITS: i32 = 0x8872;
const GL_MAX_VERTEX_UNIFORM_VECTORS: i32 = 0x8DFB;
const GL_MAX_VARYING_VECTORS: i32 = 0x8DFC;
const GL_MAX_FRAGMENT_UNIFORM_VECTORS: i32 = 0x8DFD;

// cite: frameworks-base android_opengl_GLES20.cpp#glGetString, glGetIntegerv, glGetError, glViewport, glScissor, glClearColor, glClearDepthf, glClear, glEnable, glDisable, glBlendFunc, glBlendFuncSeparate, glFrontFace, glCullFace, glDepthFunc, glDepthMask, glDepthRangef, glCreateShader, glShaderSource, glCompileShader, glDeleteShader, glGetShaderiv, glGetShaderInfoLog, glCreateProgram, glAttachShader, glBindAttribLocation, glLinkProgram, glDeleteProgram, glUseProgram, glGetProgramiv, glGetProgramInfoLog, glGetActiveAttrib, glGetActiveUniform, glGetAttribLocation, glGetUniformLocation, glUniform1i, glUniform1f, glUniform2f, glUniform3f, glUniform4f, glUniformMatrix4fv, glGenBuffers, glDeleteBuffers, glBindBuffer, glBufferData, glBufferSubData, glEnableVertexAttribArray, glDisableVertexAttribArray, glVertexAttribPointer, glGenTextures, glDeleteTextures, glActiveTexture, glBindTexture, glTexParameterf, glTexParameteri, glPixelStorei, glTexImage2D, glTexSubImage2D, glDrawArrays, glDrawElements, glFlush, glFinish
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/opengl/GLES20;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "glGetString",
                proto: "(I)Ljava/lang/String;",
                handler: gl_get_string,
            },
            MethodSpec {
                name: "glGetIntegerv",
                proto: "(I[II)V",
                handler: gl_get_integerv,
            },
            MethodSpec {
                name: "glGetError",
                proto: "()I",
                handler: gl_get_error,
            },
            MethodSpec {
                name: "glViewport",
                proto: "(IIII)V",
                handler: gl_viewport,
            },
            MethodSpec {
                name: "glScissor",
                proto: "(IIII)V",
                handler: gl_scissor,
            },
            MethodSpec {
                name: "glClearColor",
                proto: "(FFFF)V",
                handler: gl_clear_color,
            },
            MethodSpec {
                name: "glClearDepthf",
                proto: "(F)V",
                handler: gl_clear_depthf,
            },
            MethodSpec {
                name: "glClear",
                proto: "(I)V",
                handler: gl_clear,
            },
            MethodSpec {
                name: "glEnable",
                proto: "(I)V",
                handler: gl_enable,
            },
            MethodSpec {
                name: "glDisable",
                proto: "(I)V",
                handler: gl_disable,
            },
            MethodSpec {
                name: "glBlendFunc",
                proto: "(II)V",
                handler: gl_blend_func,
            },
            MethodSpec {
                name: "glBlendFuncSeparate",
                proto: "(IIII)V",
                handler: gl_blend_func_separate,
            },
            MethodSpec {
                name: "glDepthMask",
                proto: "(Z)V",
                handler: gl_depth_mask,
            },
            MethodSpec {
                name: "glFrontFace",
                proto: "(I)V",
                handler: gl_front_face,
            },
            MethodSpec {
                name: "glCullFace",
                proto: "(I)V",
                handler: gl_cull_face,
            },
            MethodSpec {
                name: "glDepthFunc",
                proto: "(I)V",
                handler: gl_depth_func,
            },
            MethodSpec {
                name: "glDepthRangef",
                proto: "(FF)V",
                handler: gl_depth_rangef,
            },
            MethodSpec {
                name: "glLineWidth",
                proto: "(F)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "glFlush",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "glFinish",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "glCreateShader",
                proto: "(I)I",
                handler: gl_create_shader,
            },
            MethodSpec {
                name: "glShaderSource",
                proto: "(ILjava/lang/String;)V",
                handler: gl_shader_source,
            },
            MethodSpec {
                name: "glCompileShader",
                proto: "(I)V",
                handler: gl_compile_shader,
            },
            MethodSpec {
                name: "glDeleteShader",
                proto: "(I)V",
                handler: gl_delete_shader,
            },
            MethodSpec {
                name: "glGetShaderiv",
                proto: "(II[II)V",
                handler: gl_get_shader_iv,
            },
            MethodSpec {
                name: "glGetShaderInfoLog",
                proto: "(I)Ljava/lang/String;",
                handler: gl_get_shader_info_log,
            },
            MethodSpec {
                name: "glCreateProgram",
                proto: "()I",
                handler: gl_create_program,
            },
            MethodSpec {
                name: "glAttachShader",
                proto: "(II)V",
                handler: gl_attach_shader,
            },
            MethodSpec {
                name: "glBindAttribLocation",
                proto: "(IILjava/lang/String;)V",
                handler: gl_bind_attrib_location,
            },
            MethodSpec {
                name: "glLinkProgram",
                proto: "(I)V",
                handler: gl_link_program,
            },
            MethodSpec {
                name: "glDeleteProgram",
                proto: "(I)V",
                handler: gl_delete_program,
            },
            MethodSpec {
                name: "glUseProgram",
                proto: "(I)V",
                handler: gl_use_program,
            },
            MethodSpec {
                name: "glGetProgramiv",
                proto: "(II[II)V",
                handler: gl_get_program_iv,
            },
            MethodSpec {
                name: "glGetProgramInfoLog",
                proto: "(I)Ljava/lang/String;",
                handler: gl_get_program_info_log,
            },
            MethodSpec {
                name: "glGetActiveAttrib",
                proto: "(III[II[II[II[BI)V",
                handler: gl_get_active_attrib,
            },
            MethodSpec {
                name: "glGetActiveUniform",
                proto: "(III[II[II[II[BI)V",
                handler: gl_get_active_uniform,
            },
            MethodSpec {
                name: "glGetAttribLocation",
                proto: "(ILjava/lang/String;)I",
                handler: gl_get_attrib_location,
            },
            MethodSpec {
                name: "glGetUniformLocation",
                proto: "(ILjava/lang/String;)I",
                handler: gl_get_uniform_location,
            },
            MethodSpec {
                name: "glUniform1i",
                proto: "(II)V",
                handler: gl_uniform_1i,
            },
            MethodSpec {
                name: "glUniform1f",
                proto: "(IF)V",
                handler: gl_uniform_1f,
            },
            MethodSpec {
                name: "glUniform2f",
                proto: "(IFF)V",
                handler: gl_uniform_2f,
            },
            MethodSpec {
                name: "glUniform3f",
                proto: "(IFFF)V",
                handler: gl_uniform_3f,
            },
            MethodSpec {
                name: "glUniform4f",
                proto: "(IFFFF)V",
                handler: gl_uniform_4f,
            },
            MethodSpec {
                name: "glUniform4fv",
                proto: "(II[FI)V",
                handler: gl_uniform_4fv,
            },
            MethodSpec {
                name: "glUniformMatrix4fv",
                proto: "(IIZ[FI)V",
                handler: gl_uniform_matrix_4fv,
            },
            MethodSpec {
                name: "glGenBuffers",
                proto: "(I[II)V",
                handler: gl_gen_buffers,
            },
            MethodSpec {
                name: "glDeleteBuffers",
                proto: "(I[II)V",
                handler: gl_delete_buffers,
            },
            MethodSpec {
                name: "glBindBuffer",
                proto: "(II)V",
                handler: gl_bind_buffer,
            },
            MethodSpec {
                name: "glBufferData",
                proto: "(IILjava/nio/Buffer;I)V",
                handler: gl_buffer_data,
            },
            MethodSpec {
                name: "glBufferSubData",
                proto: "(IIILjava/nio/Buffer;)V",
                handler: gl_buffer_sub_data,
            },
            MethodSpec {
                name: "glEnableVertexAttribArray",
                proto: "(I)V",
                handler: gl_enable_vertex_attrib_array,
            },
            MethodSpec {
                name: "glDisableVertexAttribArray",
                proto: "(I)V",
                handler: gl_disable_vertex_attrib_array,
            },
            MethodSpec {
                name: "glVertexAttribPointer",
                proto: "(IIIZII)V",
                handler: gl_vertex_attrib_pointer_vbo,
            },
            MethodSpec {
                name: "glVertexAttribPointer",
                proto: "(IIIZILjava/nio/Buffer;)V",
                handler: gl_vertex_attrib_pointer_buffer,
            },
            MethodSpec {
                name: "glGenTextures",
                proto: "(I[II)V",
                handler: gl_gen_textures,
            },
            MethodSpec {
                name: "glDeleteTextures",
                proto: "(I[II)V",
                handler: gl_delete_textures,
            },
            MethodSpec {
                name: "glActiveTexture",
                proto: "(I)V",
                handler: gl_active_texture,
            },
            MethodSpec {
                name: "glBindTexture",
                proto: "(II)V",
                handler: gl_bind_texture,
            },
            MethodSpec {
                name: "glTexParameterf",
                proto: "(IIF)V",
                handler: gl_tex_parameter_f,
            },
            MethodSpec {
                name: "glTexParameteri",
                proto: "(III)V",
                handler: gl_tex_parameter_i,
            },
            MethodSpec {
                name: "glPixelStorei",
                proto: "(II)V",
                handler: gl_pixel_store_i,
            },
            MethodSpec {
                name: "glTexImage2D",
                proto: "(IIIIIIIILjava/nio/Buffer;)V",
                handler: gl_tex_image_2d,
            },
            MethodSpec {
                name: "glTexSubImage2D",
                proto: "(IIIIIIIILjava/nio/Buffer;)V",
                handler: gl_tex_sub_image_2d,
            },
            MethodSpec {
                name: "glDrawArrays",
                proto: "(III)V",
                handler: gl_draw_arrays,
            },
            MethodSpec {
                name: "glDrawElements",
                proto: "(IIII)V",
                handler: gl_draw_elements_vbo,
            },
            MethodSpec {
                name: "glDrawElements",
                proto: "(IIILjava/nio/Buffer;)V",
                handler: gl_draw_elements_buffer,
            },
            MethodSpec {
                name: "glGetIntegerv",
                proto: "(ILjava/nio/IntBuffer;)V",
                handler: gl_get_integerv_buffer,
            },
            MethodSpec {
                name: "glGetProgramiv",
                proto: "(IILjava/nio/IntBuffer;)V",
                handler: gl_get_program_iv_buffer,
            },
            MethodSpec {
                name: "glGenTextures",
                proto: "(ILjava/nio/IntBuffer;)V",
                handler: gl_gen_textures_buffer,
            },
            MethodSpec {
                name: "glDeleteTextures",
                proto: "(ILjava/nio/IntBuffer;)V",
                handler: gl_delete_textures_buffer,
            },
            // cite: frameworks-base android_opengl_GLES20.cpp#glGenerateMipmap
            MethodSpec {
                name: "glGenerateMipmap",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "glUniform1fv",
                proto: "(IILjava/nio/FloatBuffer;)V",
                handler: gl_uniform_1fv_buffer,
            },
            MethodSpec {
                name: "glUniform4fv",
                proto: "(IILjava/nio/FloatBuffer;)V",
                handler: gl_uniform_4fv_buffer,
            },
            MethodSpec {
                name: "glUniformMatrix4fv",
                proto: "(IIZLjava/nio/FloatBuffer;)V",
                handler: gl_uniform_matrix_4fv_buffer,
            },
            MethodSpec {
                name: "glBlendEquationSeparate",
                proto: "(II)V",
                handler: gl_blend_equation_separate,
            },
            MethodSpec {
                name: "glGetShaderiv",
                proto: "(IILjava/nio/IntBuffer;)V",
                handler: gl_get_shader_iv_buffer,
            },
            MethodSpec {
                name: "glGenBuffers",
                proto: "(ILjava/nio/IntBuffer;)V",
                handler: gl_gen_buffers_buffer,
            },
            MethodSpec {
                name: "glBindFramebuffer",
                proto: "(II)V",
                handler: gl_bind_framebuffer,
            },
            MethodSpec {
                name: "glColorMask",
                proto: "(ZZZZ)V",
                handler: gl_color_mask,
            },
            MethodSpec {
                name: "glStencilMask",
                proto: "(I)V",
                handler: noop_void,
            },
            MethodSpec {
                name: "glClearStencil",
                proto: "(I)V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/opengl/GLES30;",
        superclass: Some("Landroid/opengl/GLES20;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: frameworks-base android_opengl_GLES30.cpp#glGenVertexArrays, glBindVertexArray
        methods: &[
            MethodSpec {
                name: "glGenVertexArrays",
                proto: "(ILjava/nio/IntBuffer;)V",
                handler: gl_gen_vertex_arrays_buffer,
            },
            MethodSpec {
                name: "glBindVertexArray",
                proto: "(I)V",
                handler: gl_bind_vertex_array,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn arg_f32(v: &DexValue) -> Option<f32> {
    match v {
        DexValue::Float(f) => Some(*f),
        DexValue::Int(bits) => Some(f32::from_bits(*bits as u32)),
        _ => None,
    }
}

pub(crate) fn read_nio_bytes(
    call: &FrameworkCall<'_>,
    buffer: &DexValue,
    max_len: Option<usize>,
) -> Option<Vec<u8>> {
    if matches!(buffer, DexValue::Null) {
        return None;
    }
    let key = call.value_identity_key(buffer);
    crate::framework::java::nio::buffer::sync_backing_in(call, &key);
    let nio = call.nio();
    let buf = nio.buffers.get(&key)?;
    Some(match max_len {
        Some(n) => buf.read_bytes_from_position(n),
        None => buf.remaining_bytes(),
    })
}

fn gl_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(name)]) = call.args() else {
        return Ok(None);
    };
    let text = match *name {
        GL_VENDOR => "aesopfenestra",
        GL_RENDERER => "aesopfenestra GLES2",
        GL_VERSION => "OpenGL ES 2.0 aesopfenestra",
        GL_EXTENSIONS => "",
        _ => return Ok(Some(DexExecutionResult::Value(DexValue::Null))),
    };
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        text,
    )))))
}

fn gl_get_integerv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(pname), params, DexValue::Int(offset)]) = call.args() else {
        return Ok(None);
    };
    let Ok(off) = usize::try_from(*offset) else {
        return Ok(None);
    };
    if call.vm().array_len(params).unwrap_or(0) > off {
        call.vm()
            .array_set(params, off, DexValue::Int(integer_value(*pname)));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn integer_value(pname: i32) -> i32 {
    match pname {
        GL_MAX_TEXTURE_SIZE => 4096,
        GL_MAX_VERTEX_ATTRIBS => MAX_VERTEX_ATTRIBS as i32,
        GL_MAX_TEXTURE_IMAGE_UNITS => MAX_TEXTURE_UNITS as i32,
        GL_MAX_VERTEX_UNIFORM_VECTORS => 256,
        GL_MAX_VARYING_VECTORS => 16,
        GL_MAX_FRAGMENT_UNIFORM_VECTORS => 256,
        _ => 0,
    }
}

// cite: frameworks-base android_opengl_GLES20.cpp#glGetIntegerv, glGetShaderiv, glGenBuffers
fn write_nio_ints(call: &FrameworkCall<'_>, buffer: &DexValue, values: &[i32]) -> Option<()> {
    let key = call.value_identity_key(buffer);
    let nio = call.nio();
    let buf = nio.buffers.get(&key)?;
    for (index, value) in values.iter().take(buf.remaining()).enumerate() {
        buf.write_element(buf.position + index, u64::from(*value as u32));
    }
    Some(())
}

fn gl_get_integerv_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(pname), params]) = call.args() else {
        return Ok(None);
    };
    Ok(write_nio_ints(call, params, &[integer_value(*pname)]).map(|()| DexExecutionResult::Void))
}

fn gl_get_shader_iv_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader), DexValue::Int(pname), params]) = call.args() else {
        return Ok(None);
    };
    let val = call
        .gles()
        .active_context()
        .get_shader_iv(*shader as u32, *pname as u32);
    Ok(write_nio_ints(call, params, &[val]).map(|()| DexExecutionResult::Void))
}

fn gl_gen_buffers_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), buffers]) = call.args() else {
        return Ok(None);
    };
    let Ok(count) = usize::try_from(*n) else {
        return Ok(None);
    };
    let ids = call.gles_mut().active_context_mut().gen_buffers(count);
    let ids: Vec<i32> = ids.into_iter().map(|id| id as i32).collect();
    Ok(write_nio_ints(call, buffers, &ids).map(|()| DexExecutionResult::Void))
}

fn gl_get_program_iv_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program), DexValue::Int(pname), params]) = call.args() else {
        return Ok(None);
    };
    let val = call
        .gles()
        .active_context()
        .get_program_iv(*program as u32, *pname as u32);
    Ok(write_nio_ints(call, params, &[val]).map(|()| DexExecutionResult::Void))
}

fn gl_gen_textures_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), textures]) = call.args() else {
        return Ok(None);
    };
    let Ok(count) = usize::try_from(*n) else {
        return Ok(None);
    };
    let ids = call.gles_mut().active_context_mut().gen_textures(count);
    let ids: Vec<i32> = ids.into_iter().map(|id| id as i32).collect();
    Ok(write_nio_ints(call, textures, &ids).map(|()| DexExecutionResult::Void))
}

fn gl_blend_equation_separate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(GL_FUNC_ADD), DexValue::Int(GL_FUNC_ADD)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn gl_gen_vertex_arrays_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), arrays]) = call.args() else {
        return Ok(None);
    };
    let Ok(count) = usize::try_from(*n) else {
        return Ok(None);
    };
    let ids = call
        .gles_mut()
        .active_context_mut()
        .gen_vertex_arrays(count);
    let ids: Vec<i32> = ids.into_iter().map(|id| id as i32).collect();
    Ok(write_nio_ints(call, arrays, &ids).map(|()| DexExecutionResult::Void))
}

fn gl_bind_vertex_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(array)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .bind_vertex_array(*array as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_bind_framebuffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(_target), DexValue::Int(0)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn gl_color_mask(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(1), DexValue::Int(1), DexValue::Int(1), DexValue::Int(1)]) =
        call.args()
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_error(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let mut gles = call.gles_mut();
    let ctx = gles.active_context_mut();
    let err = ctx.last_error as i32;
    ctx.last_error = 0;
    Ok(Some(DexExecutionResult::Int(err)))
}

fn gl_viewport(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(x), DexValue::Int(y), DexValue::Int(w), DexValue::Int(h)]) =
        call.args()
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .viewport(*x, *y, *w, *h);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_scissor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(x), DexValue::Int(y), DexValue::Int(w), DexValue::Int(h)]) =
        call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().scissor(*x, *y, *w, *h);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_clear_color(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([rv, gv, bv, av]) = call.args() else {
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

fn gl_clear_depthf(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([dv]) = call.args() else {
        return Ok(None);
    };
    let Some(d) = arg_f32(dv) else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().clear_depthf(d);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(mask)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().clear(*mask as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_enable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_capability(*cap as u32, true);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_disable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(cap)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_capability(*cap as u32, false);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_blend_func(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(sf), DexValue::Int(df)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .blend_func(*sf as u32, *df as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_blend_func_separate(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(sr), DexValue::Int(dr), DexValue::Int(sa), DexValue::Int(da)]) =
        call.args()
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .blend_func_separate(*sr as u32, *dr as u32, *sa as u32, *da as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_depth_mask(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(flag)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().depth_mask(*flag != 0);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_front_face(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .front_face(*mode as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_cull_face(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(mode)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().cull_face(*mode as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_depth_func(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(func)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .depth_func(*func as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_depth_rangef(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Float(near), DexValue::Float(far)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .depth_rangef(*near, *far);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_create_shader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader_type)]) = call.args() else {
        return Ok(None);
    };
    let id = call
        .gles_mut()
        .active_context_mut()
        .create_shader(*shader_type as u32);
    Ok(Some(DexExecutionResult::Int(id as i32)))
}

fn gl_shader_source(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader), src_arg]) = call.args() else {
        return Ok(None);
    };
    let source = call.vm().string_text(src_arg).unwrap_or_default();
    call.gles_mut()
        .active_context_mut()
        .shader_source(*shader as u32, source);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_compile_shader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .compile_shader(*shader as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_delete_shader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .delete_shader(*shader as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_shader_iv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader), DexValue::Int(pname), params, DexValue::Int(offset)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Ok(off) = usize::try_from(*offset) else {
        return Ok(None);
    };
    let val = call
        .gles()
        .active_context()
        .get_shader_iv(*shader as u32, *pname as u32);
    if call.vm().array_len(params).unwrap_or(0) > off {
        call.vm().array_set(params, off, DexValue::Int(val));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_shader_info_log(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(shader)]) = call.args() else {
        return Ok(None);
    };
    let log = call
        .gles()
        .active_context()
        .get_shader_info_log(*shader as u32);
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        log,
    )))))
}

fn gl_create_program(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let id = call.gles_mut().active_context_mut().create_program();
    Ok(Some(DexExecutionResult::Int(id as i32)))
}

fn gl_attach_shader(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program), DexValue::Int(shader)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .attach_shader(*program as u32, *shader as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_bind_attrib_location(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program), DexValue::Int(index), name_arg]) = call.args() else {
        return Ok(None);
    };
    let name = call.vm().string_text(name_arg).unwrap_or_default();
    call.gles_mut()
        .active_context_mut()
        .bind_attrib_location(*program as u32, *index as u32, name);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_link_program(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .link_program(*program as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_delete_program(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .delete_program(*program as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_use_program(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .use_program(*program as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_program_iv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program), DexValue::Int(pname), params, DexValue::Int(offset)]) =
        call.args()
    else {
        return Ok(None);
    };
    let Ok(off) = usize::try_from(*offset) else {
        return Ok(None);
    };
    let val = call
        .gles()
        .active_context()
        .get_program_iv(*program as u32, *pname as u32);
    if call.vm().array_len(params).unwrap_or(0) > off {
        call.vm().array_set(params, off, DexValue::Int(val));
    }
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_program_info_log(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program)]) = call.args() else {
        return Ok(None);
    };
    let log = call
        .gles()
        .active_context()
        .get_program_info_log(*program as u32);
    Ok(Some(DexExecutionResult::Value(DexValue::String(Rc::from(
        log,
    )))))
}

fn write_active_symbol(
    call: &FrameworkCall<'_>,
    bufsize: i32,
    length_arr: &DexValue,
    length_off: i32,
    size_arr: &DexValue,
    size_off: i32,
    type_arr: &DexValue,
    type_off: i32,
    name_arr: &DexValue,
    name_off: i32,
    symbol: Option<(String, u32)>,
) {
    let Some((name, gl_ty)) = symbol else {
        return;
    };
    let max_bytes = usize::try_from(bufsize).unwrap_or(0);
    let raw = name.as_bytes();
    let copy_len = raw.len().min(max_bytes.saturating_sub(1));
    if let Ok(off) = usize::try_from(length_off) {
        if call.vm().array_len(length_arr).unwrap_or(0) > off {
            call.vm()
                .array_set(length_arr, off, DexValue::Int(copy_len as i32));
        }
    }
    if let Ok(off) = usize::try_from(size_off) {
        if call.vm().array_len(size_arr).unwrap_or(0) > off {
            call.vm().array_set(size_arr, off, DexValue::Int(1));
        }
    }
    if let Ok(off) = usize::try_from(type_off) {
        if call.vm().array_len(type_arr).unwrap_or(0) > off {
            call.vm()
                .array_set(type_arr, off, DexValue::Int(gl_ty as i32));
        }
    }
    if let Ok(off) = usize::try_from(name_off) {
        let arr_len = call.vm().array_len(name_arr).unwrap_or(0);
        for (i, &b) in raw[..copy_len].iter().enumerate() {
            if off + i < arr_len {
                call.vm()
                    .array_set(name_arr, off + i, DexValue::Int(i32::from(b as i8)));
            }
        }
        if off + copy_len < arr_len {
            call.vm()
                .array_set(name_arr, off + copy_len, DexValue::Int(0));
        }
    }
}

fn gl_get_active_attrib(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(program), DexValue::Int(index), DexValue::Int(bufsize), length_arr, DexValue::Int(length_off), size_arr, DexValue::Int(size_off), type_arr, DexValue::Int(type_off), name_arr, DexValue::Int(name_off)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let sym = call
        .gles()
        .active_context()
        .programs
        .get(&(*program as u32))
        .and_then(|p| p.active_attribs.get(*index as usize))
        .map(|s| (s.name.clone(), s.ty.gl_type()));
    write_active_symbol(
        call,
        *bufsize,
        length_arr,
        *length_off,
        size_arr,
        *size_off,
        type_arr,
        *type_off,
        name_arr,
        *name_off,
        sym,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_active_uniform(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(program), DexValue::Int(index), DexValue::Int(bufsize), length_arr, DexValue::Int(length_off), size_arr, DexValue::Int(size_off), type_arr, DexValue::Int(type_off), name_arr, DexValue::Int(name_off)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let sym = call
        .gles()
        .active_context()
        .programs
        .get(&(*program as u32))
        .and_then(|p| p.active_uniforms.get(*index as usize))
        .map(|s| (s.name.clone(), s.ty.gl_type()));
    write_active_symbol(
        call,
        *bufsize,
        length_arr,
        *length_off,
        size_arr,
        *size_off,
        type_arr,
        *type_off,
        name_arr,
        *name_off,
        sym,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn gl_get_attrib_location(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program), name_arg]) = call.args() else {
        return Ok(None);
    };
    let name = call.vm().string_text(name_arg).unwrap_or_default();
    let loc = call
        .gles()
        .active_context()
        .get_attrib_location(*program as u32, &name);
    Ok(Some(DexExecutionResult::Int(loc)))
}

fn gl_get_uniform_location(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(program), name_arg]) = call.args() else {
        return Ok(None);
    };
    let name = call.vm().string_text(name_arg).unwrap_or_default();
    let loc = call
        .gles()
        .active_context()
        .get_uniform_location(*program as u32, &name);
    Ok(Some(DexExecutionResult::Int(loc)))
}

fn gl_uniform_1i(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), DexValue::Int(x)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Int(*x));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_1f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), xv]) = call.args() else {
        return Ok(None);
    };
    let Some(x) = arg_f32(xv) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Float(x));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_2f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), xv, yv]) = call.args() else {
        return Ok(None);
    };
    let (Some(x), Some(y)) = (arg_f32(xv), arg_f32(yv)) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Vec2([x, y]));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_3f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), xv, yv, zv]) = call.args() else {
        return Ok(None);
    };
    let (Some(x), Some(y), Some(z)) = (arg_f32(xv), arg_f32(yv), arg_f32(zv)) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Vec3([x, y, z]));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_4f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), xv, yv, zv, wv]) = call.args() else {
        return Ok(None);
    };
    let (Some(x), Some(y), Some(z), Some(w)) = (arg_f32(xv), arg_f32(yv), arg_f32(zv), arg_f32(wv))
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Vec4([x, y, z, w]));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_4fv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), DexValue::Int(_count), arr, DexValue::Int(offset)]) = call.args()
    else {
        return Ok(None);
    };
    let Ok(off) = usize::try_from(*offset) else {
        return Ok(None);
    };
    let mut v = [0.0f32; 4];
    for (i, slot) in v.iter_mut().enumerate() {
        *slot = call
            .vm()
            .array_get(arr, off + i)
            .and_then(|val| arg_f32(&val))
            .unwrap_or(0.0);
    }
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Vec4(v));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_matrix_4fv(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(loc), DexValue::Int(_count), DexValue::Int(transpose), arr, DexValue::Int(offset)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let Ok(off) = usize::try_from(*offset) else {
        return Ok(None);
    };
    let mut m = [0.0f32; 16];
    for (i, slot) in m.iter_mut().enumerate() {
        *slot = call
            .vm()
            .array_get(arr, off + i)
            .and_then(|val| arg_f32(&val))
            .unwrap_or(0.0);
    }
    Ok(Some(set_uniform_matrix(call, *loc, *transpose, m)))
}

fn gl_uniform_matrix_4fv_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), DexValue::Int(_count), DexValue::Int(transpose), buffer]) =
        call.args()
    else {
        return Ok(None);
    };
    let Some(m) = read_nio_floats(call, buffer) else {
        return Ok(None);
    };
    Ok(Some(set_uniform_matrix(call, *loc, *transpose, m)))
}

// cite: frameworks-base android_opengl_GLES20.cpp#glUniform1fv, glUniform4fv
fn read_nio_floats<const N: usize>(
    call: &FrameworkCall<'_>,
    buffer: &DexValue,
) -> Option<[f32; N]> {
    let key = call.value_identity_key(buffer);
    let nio = call.nio();
    let buf = nio.buffers.get(&key)?;
    let mut values = [0.0f32; N];
    for (i, slot) in values.iter_mut().enumerate() {
        *slot = f32::from_bits(buf.read_element(buf.position + i)? as u32);
    }
    Some(values)
}

fn gl_uniform_1fv_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), DexValue::Int(1), buffer]) = call.args() else {
        return Ok(None);
    };
    let Some([x]) = read_nio_floats(call, buffer) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Float(x));
    Ok(Some(DexExecutionResult::Void))
}

fn gl_uniform_4fv_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(loc), DexValue::Int(1), buffer]) = call.args() else {
        return Ok(None);
    };
    let Some(v) = read_nio_floats(call, buffer) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .set_uniform(*loc, GlslVal::Vec4(v));
    Ok(Some(DexExecutionResult::Void))
}

fn set_uniform_matrix(
    call: &mut FrameworkCall<'_>,
    loc: i32,
    transpose: i32,
    mut m: [f32; 16],
) -> DexExecutionResult {
    if transpose != 0 {
        let copy = m;
        for r in 0..4 {
            for c in 0..4 {
                m[c * 4 + r] = copy[r * 4 + c];
            }
        }
    }
    call.gles_mut()
        .active_context_mut()
        .set_uniform(loc, GlslVal::Mat4(m));
    DexExecutionResult::Void
}

fn gl_gen_buffers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), buffers, DexValue::Int(offset)]) = call.args() else {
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

fn gl_delete_buffers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), buffers, DexValue::Int(offset)]) = call.args() else {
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

fn gl_bind_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(target), DexValue::Int(buffer)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .bind_buffer(*target as u32, *buffer as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_buffer_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(target), DexValue::Int(size), data_buf, DexValue::Int(_usage)]) =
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

fn gl_buffer_sub_data(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(target), DexValue::Int(offset), DexValue::Int(size), data_buf]) =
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

fn gl_enable_vertex_attrib_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .enable_vertex_attrib_array(*index as u32, true);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_disable_vertex_attrib_array(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .enable_vertex_attrib_array(*index as u32, false);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_vertex_attrib_pointer_vbo(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(index), DexValue::Int(size), DexValue::Int(data_type), DexValue::Int(normalized), DexValue::Int(stride), DexValue::Int(offset)],
    ) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .vertex_attrib_pointer_vbo(
            *index as u32,
            (*size).max(0) as usize,
            *data_type as u32,
            *normalized != 0,
            (*stride).max(0) as usize,
            (*offset).max(0) as usize,
        );
    Ok(Some(DexExecutionResult::Void))
}

fn gl_vertex_attrib_pointer_buffer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(index), DexValue::Int(size), DexValue::Int(data_type), DexValue::Int(normalized), DexValue::Int(stride), buffer],
    ) = call.args()
    else {
        return Ok(None);
    };
    let bytes = read_nio_bytes(call, buffer, None).unwrap_or_default();
    call.gles_mut()
        .active_context_mut()
        .vertex_attrib_pointer_client(
            *index as u32,
            (*size).max(0) as usize,
            *data_type as u32,
            *normalized != 0,
            (*stride).max(0) as usize,
            bytes,
        );
    Ok(Some(DexExecutionResult::Void))
}

fn gl_gen_textures(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), textures, DexValue::Int(offset)]) = call.args() else {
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

fn gl_delete_textures(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), textures, DexValue::Int(offset)]) = call.args() else {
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

fn gl_delete_textures_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(n), textures]) = call.args() else {
        return Ok(None);
    };
    let key = call.value_identity_key(textures);
    let ids = {
        let nio = call.nio();
        let Some(buf) = nio.buffers.get(&key) else {
            return Ok(None);
        };
        (0..usize::try_from(*n).unwrap_or(0).min(buf.remaining()))
            .filter_map(|i| buf.read_element(buf.position + i))
            .map(|bits| bits as u32)
            .collect::<Vec<_>>()
    };
    call.gles_mut().active_context_mut().delete_textures(&ids);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_active_texture(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(texture)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .active_texture(*texture as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_bind_texture(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(target), DexValue::Int(texture)]) = call.args() else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .bind_texture(*target as u32, *texture as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_tex_parameter_f(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(target), DexValue::Int(pname), param_v]) = call.args() else {
        return Ok(None);
    };
    let Some(param) = arg_f32(param_v) else {
        return Ok(None);
    };
    call.gles_mut()
        .active_context_mut()
        .tex_parameter(*target as u32, *pname as u32, param as u32);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_tex_parameter_i(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(target), DexValue::Int(pname), DexValue::Int(param)]) = call.args()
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

fn gl_pixel_store_i(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(pname), DexValue::Int(param)]) = call.args() else {
        return Ok(None);
    };
    if *pname == 0x0CF5 && *param > 0 {
        call.gles_mut().active_context_mut().unpack_alignment = *param as u32;
    }
    Ok(Some(DexExecutionResult::Void))
}

fn gl_tex_image_2d(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(target), DexValue::Int(_level), DexValue::Int(_internal_format), DexValue::Int(width), DexValue::Int(height), DexValue::Int(_border), DexValue::Int(format), DexValue::Int(pixel_type), pixels_buf],
    ) = call.args()
    else {
        return Ok(None);
    };
    let pixels = read_nio_bytes(call, pixels_buf, None);
    call.gles_mut().active_context_mut().tex_image_2d(
        *target as u32,
        (*width).max(0) as u32,
        (*height).max(0) as u32,
        *format as u32,
        *pixel_type as u32,
        pixels.as_deref(),
    );
    Ok(Some(DexExecutionResult::Void))
}

fn gl_tex_sub_image_2d(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(target), DexValue::Int(_level), DexValue::Int(xoffset), DexValue::Int(yoffset), DexValue::Int(width), DexValue::Int(height), DexValue::Int(format), DexValue::Int(pixel_type), pixels_buf],
    ) = call.args()
    else {
        return Ok(None);
    };
    if let Some(pixels) = read_nio_bytes(call, pixels_buf, None) {
        call.gles_mut().active_context_mut().tex_sub_image_2d(
            *target as u32,
            (*xoffset).max(0) as u32,
            (*yoffset).max(0) as u32,
            (*width).max(0) as u32,
            (*height).max(0) as u32,
            *format as u32,
            *pixel_type as u32,
            &pixels,
        );
    }
    Ok(Some(DexExecutionResult::Void))
}

fn gl_draw_arrays(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(mode), DexValue::Int(first), DexValue::Int(count)]) = call.args()
    else {
        return Ok(None);
    };
    call.gles_mut().active_context_mut().draw_arrays(
        *mode as u32,
        (*first).max(0) as usize,
        (*count).max(0) as usize,
    );
    Ok(Some(DexExecutionResult::Void))
}

fn gl_draw_elements_vbo(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(
        [DexValue::Int(mode), DexValue::Int(count), DexValue::Int(index_type), DexValue::Int(offset)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let elem_size = if *index_type == 0x1401 { 1 } else { 2 };
    let off = (*offset).max(0) as usize;
    let byte_len = (*count).max(0) as usize * elem_size;
    let mut gles = call.gles_mut();
    let ctx = gles.active_context_mut();
    let raw = ctx
        .buffers
        .get(&ctx.bound_element_buffer)
        .and_then(|b| b.get(off..off + byte_len))
        .map(|s| s.to_vec())
        .unwrap_or_default();
    ctx.draw_elements(*mode as u32, *index_type as u32, &raw);
    Ok(Some(DexExecutionResult::Void))
}

fn gl_draw_elements_buffer(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::Int(mode), DexValue::Int(count), DexValue::Int(index_type), indices_buf]) =
        call.args()
    else {
        return Ok(None);
    };
    let elem_size = if *index_type == 0x1401 { 1 } else { 2 };
    let byte_len = (*count).max(0) as usize * elem_size;
    if let Some(raw) = read_nio_bytes(call, indices_buf, Some(byte_len)) {
        call.gles_mut()
            .active_context_mut()
            .draw_elements(*mode as u32, *index_type as u32, &raw);
    }
    Ok(Some(DexExecutionResult::Void))
}
