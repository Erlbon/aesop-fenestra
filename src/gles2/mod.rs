pub(crate) mod backend;
pub(crate) mod context;
pub(crate) mod gles1;
pub(crate) mod glsl;
pub(crate) mod raster;
#[cfg(all(feature = "gpu", not(target_family = "wasm")))]
pub(crate) mod wgpu_backend;
#[cfg(all(feature = "gpu", not(target_family = "wasm")))]
pub(crate) mod wgpu_presenter;
#[cfg(all(feature = "gpu", not(target_family = "wasm")))]
pub(crate) mod wgsl_codegen;

pub(crate) use context::Gles2Context;

#[cfg(test)]
mod tests {
    use super::context::*;
    use super::glsl::{GlslVal, GL_FLOAT};
    use super::raster::{GL_ONE_MINUS_SRC_ALPHA, GL_SRC_ALPHA};
    use super::Gles2Context;

    #[test]
    fn gles2_textured_quad_renders_expected_rgba_pixels() {
        // cite: frameworks-base android_opengl_GLES20.cpp#glCreateShader, glCompileShader, glLinkProgram, glTexImage2D, glDrawArrays
        let mut ctx = Gles2Context::new(4, 4);
        ctx.viewport(0, 0, 4, 4);
        ctx.set_clear_color(0.0, 0.0, 0.0, 1.0);
        ctx.clear(0x4000);

        let vs = ctx.create_shader(GL_VERTEX_SHADER);
        ctx.shader_source(
            vs,
            "uniform mat4 u_mvp;\nattribute vec4 a_pos;\nattribute vec2 a_uv;\nvarying vec2 v_uv;\nvoid main() {\n  v_uv = a_uv;\n  gl_Position = u_mvp * a_pos;\n}".to_owned(),
        );
        ctx.compile_shader(vs);
        assert_eq!(ctx.get_shader_iv(vs, GL_COMPILE_STATUS), 1);

        let fs = ctx.create_shader(GL_FRAGMENT_SHADER);
        ctx.shader_source(
            fs,
            "precision mediump float;\nuniform sampler2D u_tex;\nvarying vec2 v_uv;\nvoid main() {\n  gl_FragColor = texture2D(u_tex, v_uv);\n}".to_owned(),
        );
        ctx.compile_shader(fs);
        assert_eq!(ctx.get_shader_iv(fs, GL_COMPILE_STATUS), 1);

        let prog = ctx.create_program();
        ctx.attach_shader(prog, vs);
        ctx.attach_shader(prog, fs);
        ctx.bind_attrib_location(prog, 0, "a_pos".to_owned());
        ctx.bind_attrib_location(prog, 1, "a_uv".to_owned());
        ctx.link_program(prog);
        assert_eq!(ctx.get_program_iv(prog, GL_LINK_STATUS), 1);
        assert_eq!(ctx.get_program_iv(prog, GL_ACTIVE_ATTRIBUTES), 2);
        assert_eq!(ctx.get_program_iv(prog, GL_ACTIVE_UNIFORMS), 2);
        assert_eq!(ctx.get_attrib_location(prog, "a_pos"), 0);
        assert_eq!(ctx.get_attrib_location(prog, "a_uv"), 1);

        let u_mvp = ctx.get_uniform_location(prog, "u_mvp");
        let u_tex = ctx.get_uniform_location(prog, "u_tex");
        assert!(u_mvp >= 0 && u_tex >= 0);

        ctx.use_program(prog);
        let identity = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        ctx.set_uniform(u_mvp, GlslVal::Mat4(identity));
        ctx.set_uniform(u_tex, GlslVal::Int(0));

        let tex = ctx.gen_textures(1)[0];
        ctx.active_texture(GL_TEXTURE0);
        ctx.bind_texture(GL_TEXTURE_2D, tex);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2801, 0x2600);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2800, 0x2600);
        let texels = [
            255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        ctx.tex_image_2d(
            GL_TEXTURE_2D,
            2,
            2,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            Some(&texels),
        );

        let verts: [f32; 16] = [
            -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        ];
        let mut bytes = Vec::with_capacity(verts.len() * 4);
        for v in verts {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let vbo = ctx.gen_buffers(1)[0];
        ctx.bind_buffer(GL_ARRAY_BUFFER, vbo);
        ctx.buffer_data(GL_ARRAY_BUFFER, bytes.len(), Some(bytes));

        ctx.enable_vertex_attrib_array(0, true);
        ctx.vertex_attrib_pointer_vbo(0, 2, GL_FLOAT, false, 16, 0);
        ctx.enable_vertex_attrib_array(1, true);
        ctx.vertex_attrib_pointer_vbo(1, 2, GL_FLOAT, false, 16, 8);

        ctx.draw_arrays(GL_TRIANGLE_STRIP, 0, 4);

        let rgba = ctx.snapshot_top_down_rgba();
        assert_eq!(rgba.len(), 4 * 4 * 4);
        assert_eq!(&rgba[0..4], &[0, 0, 255, 255]);
        assert_eq!(&rgba[12..16], &[255, 255, 0, 255]);
        let bottom_row = 3 * 4 * 4;
        assert_eq!(&rgba[bottom_row..bottom_row + 4], &[255, 0, 0, 255]);
        assert_eq!(&rgba[bottom_row + 12..bottom_row + 16], &[0, 255, 0, 255]);
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    #[test]
    fn swizzle_assignment_two_argument_atan_and_early_return_translate_to_valid_wgsl() {
        use wgpu::naga;
        // cite: frameworks-base android_opengl_GLES20.cpp#glCompileShader, glLinkProgram
        let mut ctx = Gles2Context::new(4, 4);
        let vs = ctx.create_shader(GL_VERTEX_SHADER);
        ctx.shader_source(
            vs,
            "attribute vec4 a_pos;\nvoid main() {\n  gl_Position = a_pos;\n}".to_owned(),
        );
        ctx.compile_shader(vs);
        let fs = ctx.create_shader(GL_FRAGMENT_SHADER);
        ctx.shader_source(
            fs,
            "precision mediump float;\nvoid main() {\n  vec4 c = vec4(0.0);\n  c.rg = vec2(atan(1.0, 0.5), 0.5);\n  gl_FragColor = c;\n  if (c.r > 0.0) {\n    return;\n  }\n}".to_owned(),
        );
        ctx.compile_shader(fs);
        let prog = ctx.create_program();
        ctx.attach_shader(prog, vs);
        ctx.attach_shader(prog, fs);
        ctx.link_program(prog);

        let wgsl = super::wgsl_codegen::compile_program_to_wgsl(&ctx.programs[&prog])
            .expect("program translates")
            .fragment_wgsl;
        let module = naga::front::wgsl::parse_str(&wgsl).expect("WGSL parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("WGSL is valid");
    }

    #[test]
    fn vertex_array_binding_keeps_its_own_attributes() {
        // cite: frameworks-base android_opengl_GLES30.cpp#glGenVertexArrays, glBindVertexArray
        let mut ctx = Gles2Context::new(4, 4);
        let array = ctx.gen_vertex_arrays(1)[0];
        ctx.bind_vertex_array(array);
        ctx.enable_vertex_attrib_array(0, true);
        ctx.bind_vertex_array(0);
        assert!(!ctx.vertex_attribs[0].enabled);
        ctx.bind_vertex_array(array);
        assert!(ctx.vertex_attribs[0].enabled);
    }

    #[test]
    fn gles2_alpha_blend_and_scissor_match_spec() {
        // cite: frameworks-base android_opengl_GLES20.cpp#glEnable, glBlendFunc, glScissor, glDrawElements
        let mut ctx = Gles2Context::new(4, 4);
        ctx.viewport(0, 0, 4, 4);
        ctx.set_clear_color(0.0, 0.0, 1.0, 1.0);
        ctx.clear(0x4000);

        let vs = ctx.create_shader(GL_VERTEX_SHADER);
        ctx.shader_source(
            vs,
            "attribute vec4 a_pos;\nvoid main() {\n  gl_Position = a_pos;\n}".to_owned(),
        );
        ctx.compile_shader(vs);
        let fs = ctx.create_shader(GL_FRAGMENT_SHADER);
        ctx.shader_source(
            fs,
            "precision mediump float;\nuniform vec4 u_color;\nvoid main() {\n  gl_FragColor = u_color;\n}".to_owned(),
        );
        ctx.compile_shader(fs);
        let prog = ctx.create_program();
        ctx.attach_shader(prog, vs);
        ctx.attach_shader(prog, fs);
        ctx.bind_attrib_location(prog, 0, "a_pos".to_owned());
        ctx.link_program(prog);
        ctx.use_program(prog);
        let u_color = ctx.get_uniform_location(prog, "u_color");
        ctx.set_uniform(u_color, GlslVal::Vec4([1.0, 0.0, 0.0, 0.5]));

        ctx.set_capability(GL_BLEND, true);
        ctx.blend_func(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        ctx.set_capability(GL_SCISSOR_TEST, true);
        ctx.scissor(0, 0, 2, 2);

        let verts: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0];
        let mut vbytes = Vec::new();
        for v in verts {
            vbytes.extend_from_slice(&v.to_le_bytes());
        }
        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let mut ibytes = Vec::new();
        for i in indices {
            ibytes.extend_from_slice(&i.to_le_bytes());
        }
        ctx.enable_vertex_attrib_array(0, true);
        ctx.vertex_attrib_pointer_client(0, 2, GL_FLOAT, false, 8, vbytes);
        ctx.draw_elements(GL_TRIANGLES, GL_UNSIGNED_SHORT, &ibytes);

        let rgba = ctx.snapshot_top_down_rgba();
        assert_eq!(&rgba[0..4], &[0, 0, 255, 255]);
        let bottom_row = 3 * 4 * 4;
        assert!((rgba[bottom_row] as i32 - 128).abs() <= 2);
        assert_eq!(rgba[bottom_row + 1], 0);
        assert!((rgba[bottom_row + 2] as i32 - 128).abs() <= 2);
    }

    #[test]
    fn gles2_near_plane_clipping_preserves_visible_portion_without_wrapping() {
        // cite: frameworks-base android_opengl_GLES20.cpp#glDrawArrays
        use super::gles1::{GL_MODELVIEW, GL_PROJECTION, GL_VERTEX_ARRAY};

        let mut ctx = Gles2Context::new(16, 16);
        ctx.viewport(0, 0, 16, 16);
        ctx.set_clear_color(0.0, 0.0, 0.0, 1.0);
        ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        ctx.gles1.matrix_mode(GL_PROJECTION);
        ctx.gles1.load_identity();
        ctx.gles1.perspective(90.0, 1.0, 1.0, 20.0);
        ctx.gles1.matrix_mode(GL_MODELVIEW);
        ctx.gles1.load_identity();

        ctx.gles1.current_color = [0.0, 1.0, 0.0, 1.0];
        ctx.gles1.set_client_state(GL_VERTEX_ARRAY, true);
        let verts: [f32; 9] = [-2.0, -2.0, -3.0, 2.0, -2.0, -3.0, 0.0, 2.0, 1.0];
        let mut bytes = Vec::with_capacity(verts.len() * 4);
        for v in verts {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, bytes);
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);

        let rgba = ctx.snapshot_top_down_rgba();
        let center = (8 * 16 + 8) * 4;
        assert_eq!(&rgba[center..center + 4], &[0, 255, 0, 255]);
    }

    #[test]
    fn gles2_depth_test_and_cull_face_respect_front_face_winding() {
        // cite: frameworks-base android_opengl_GLES20.cpp#glEnable, glFrontFace, glCullFace, glDepthFunc
        use super::gles1::{GL_MODELVIEW, GL_PROJECTION, GL_VERTEX_ARRAY};
        use super::raster::{GL_BACK, GL_CCW, GL_CW, GL_LESS};

        let mut ctx = Gles2Context::new(8, 8);
        ctx.viewport(0, 0, 8, 8);
        ctx.set_clear_color(0.0, 0.0, 0.0, 1.0);
        ctx.clear_depthf(1.0);
        ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        ctx.set_capability(GL_DEPTH_TEST, true);
        ctx.depth_func(GL_LESS);
        ctx.set_capability(GL_CULL_FACE, true);
        ctx.front_face(GL_CCW);
        ctx.cull_face(GL_BACK);

        ctx.gles1.matrix_mode(GL_PROJECTION);
        ctx.gles1.load_identity();
        ctx.gles1.matrix_mode(GL_MODELVIEW);
        ctx.gles1.load_identity();
        ctx.gles1.set_client_state(GL_VERTEX_ARRAY, true);

        let to_bytes = |v: &[f32]| -> Vec<u8> {
            let mut out = Vec::with_capacity(v.len() * 4);
            for f in v {
                out.extend_from_slice(&f.to_le_bytes());
            }
            out
        };

        let near_ccw: [f32; 9] = [-1.0, -1.0, -0.5, 1.0, -1.0, -0.5, 0.0, 1.0, -0.5];
        ctx.gles1.current_color = [1.0, 0.0, 0.0, 1.0];
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&near_ccw));
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);

        let far_ccw: [f32; 9] = [-1.0, -1.0, 0.5, 1.0, -1.0, 0.5, 0.0, 1.0, 0.5];
        ctx.gles1.current_color = [0.0, 0.0, 1.0, 1.0];
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&far_ccw));
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);

        let cw_closer: [f32; 9] = [-1.0, -1.0, -0.8, 0.0, 1.0, -0.8, 1.0, -1.0, -0.8];
        ctx.gles1.current_color = [0.0, 1.0, 0.0, 1.0];
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&cw_closer));
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);

        let rgba = ctx.snapshot_top_down_rgba();
        let center = (4 * 8 + 4) * 4;
        assert_eq!(&rgba[center..center + 4], &[255, 0, 0, 255]);

        ctx.front_face(GL_CW);
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);
        let rgba2 = ctx.snapshot_top_down_rgba();
        assert_eq!(&rgba2[center..center + 4], &[0, 255, 0, 255]);
    }

    #[test]
    fn gles1_matrix_stack_glu_perspective_look_at_and_textured_quad_render() {
        // cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glMatrixMode, glPushMatrix, glPopMatrix, glTranslatef, glRotatef, glDrawElements
        use super::gles1::{
            GL_MODELVIEW, GL_PROJECTION, GL_TEXTURE_COORD_ARRAY, GL_VERTEX_ARRAY, MAT4_IDENTITY,
        };

        let mut ctx = Gles2Context::new(8, 8);
        ctx.viewport(0, 0, 8, 8);
        ctx.set_clear_color(0.0, 0.0, 0.0, 1.0);
        ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

        ctx.gles1.matrix_mode(GL_PROJECTION);
        ctx.gles1.load_identity();
        ctx.gles1.perspective(60.0, 1.0, 0.5, 50.0);

        ctx.gles1.matrix_mode(GL_MODELVIEW);
        ctx.gles1.load_identity();
        ctx.gles1.push_matrix();
        ctx.gles1.translatef(2.0, 3.0, 4.0);
        assert_ne!(ctx.gles1.current_matrix(), MAT4_IDENTITY);
        ctx.gles1.pop_matrix();
        assert_eq!(ctx.gles1.current_matrix(), MAT4_IDENTITY);

        ctx.gles1
            .look_at(0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0);

        let tex = ctx.gen_textures(1)[0];
        ctx.bind_texture(GL_TEXTURE_2D, tex);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2801, 0x2600);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2800, 0x2600);
        let texel = [255u8, 128, 0, 255];
        ctx.tex_image_2d(GL_TEXTURE_2D, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, Some(&texel));

        ctx.gles1.texture_2d_enabled = true;
        ctx.gles1.current_color = [1.0, 1.0, 1.0, 1.0];
        ctx.gles1.set_client_state(GL_VERTEX_ARRAY, true);
        ctx.gles1.set_client_state(GL_TEXTURE_COORD_ARRAY, true);

        let quad: [f32; 20] = [
            -2.0, -2.0, 0.0, 0.0, 0.0, 2.0, -2.0, 0.0, 1.0, 0.0, 2.0, 2.0, 0.0, 1.0, 1.0, -2.0,
            2.0, 0.0, 0.0, 1.0,
        ];
        let mut vbytes = Vec::with_capacity(quad.len() * 4);
        for f in quad {
            vbytes.extend_from_slice(&f.to_le_bytes());
        }
        let vbo = ctx.gen_buffers(1)[0];
        ctx.bind_buffer(GL_ARRAY_BUFFER, vbo);
        ctx.buffer_data(GL_ARRAY_BUFFER, vbytes.len(), Some(vbytes));
        ctx.gles1_set_pointer_vbo(GL_VERTEX_ARRAY, 3, GL_FLOAT, 20, 0);
        ctx.gles1_set_pointer_vbo(GL_TEXTURE_COORD_ARRAY, 2, GL_FLOAT, 20, 12);

        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let mut ibytes = Vec::with_capacity(12);
        for i in indices {
            ibytes.extend_from_slice(&i.to_le_bytes());
        }
        let ibo = ctx.gen_buffers(1)[0];
        ctx.bind_buffer(GL_ELEMENT_ARRAY_BUFFER, ibo);
        ctx.buffer_data(GL_ELEMENT_ARRAY_BUFFER, ibytes.len(), Some(ibytes));

        ctx.gles1_draw_elements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, 0, None);

        let rgba = ctx.snapshot_top_down_rgba();
        let center = (4 * 8 + 4) * 4;
        assert_eq!(&rgba[center..center + 4], &[255, 128, 0, 255]);
    }

    #[test]
    fn gles1_texture_matrix_transforms_uv_coordinates() {
        // cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glMatrixMode, glTranslatef, glScalef
        use super::gles1::{GL_TEXTURE, GL_TEXTURE_COORD_ARRAY, GL_VERTEX_ARRAY};

        let mut ctx = Gles2Context::new(8, 8);
        ctx.viewport(0, 0, 8, 8);
        ctx.set_clear_color(0.0, 0.0, 0.0, 1.0);
        ctx.clear(GL_COLOR_BUFFER_BIT);

        let tex = ctx.gen_textures(1)[0];
        ctx.bind_texture(GL_TEXTURE_2D, tex);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2801, 0x2600);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2800, 0x2600);
        let pixels = [255u8, 0, 0, 255, 0, 255, 0, 255];
        ctx.tex_image_2d(
            GL_TEXTURE_2D,
            2,
            1,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            Some(&pixels),
        );

        ctx.gles1.texture_2d_enabled = true;
        ctx.gles1.current_color = [1.0, 1.0, 1.0, 1.0];
        ctx.gles1.set_client_state(GL_VERTEX_ARRAY, true);
        ctx.gles1.set_client_state(GL_TEXTURE_COORD_ARRAY, true);

        let to_bytes = |v: &[f32]| -> Vec<u8> {
            let mut out = Vec::with_capacity(v.len() * 4);
            for f in v {
                out.extend_from_slice(&f.to_le_bytes());
            }
            out
        };
        let verts: [f32; 12] = [
            -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0,
        ];
        let uvs: [f32; 12] = [
            0.25, 0.5, 0.25, 0.5, 0.25, 0.5, 0.25, 0.5, 0.25, 0.5, 0.25, 0.5,
        ];
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 2, GL_FLOAT, 8, to_bytes(&verts));
        ctx.gles1_set_pointer_buffer(GL_TEXTURE_COORD_ARRAY, 2, GL_FLOAT, 8, to_bytes(&uvs));

        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 6);
        let center = (4 * 8 + 4) * 4;
        assert_eq!(
            &ctx.snapshot_top_down_rgba()[center..center + 4],
            &[255, 0, 0, 255]
        );

        ctx.gles1.matrix_mode(GL_TEXTURE);
        ctx.gles1.load_identity();
        ctx.gles1.translatef(0.5, 0.0, 0.0);
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 6);
        assert_eq!(
            &ctx.snapshot_top_down_rgba()[center..center + 4],
            &[0, 255, 0, 255]
        );
    }

    #[test]
    fn gles1_tex_env_replace_and_alpha_test_respect_spec() {
        // cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glAlphaFunc, glTexEnvf
        use super::context::GL_ALPHA_TEST;
        use super::gles1::{
            GL_MODULATE, GL_REPLACE, GL_TEXTURE_COORD_ARRAY, GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE,
            GL_VERTEX_ARRAY,
        };
        use super::raster::{GL_GREATER, GL_LESS};

        let mut ctx = Gles2Context::new(8, 8);
        ctx.viewport(0, 0, 8, 8);
        ctx.set_clear_color(0.0, 0.0, 0.0, 1.0);
        ctx.clear_depthf(1.0);
        ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        ctx.set_capability(GL_DEPTH_TEST, true);
        ctx.depth_func(GL_LESS);

        let tex = ctx.gen_textures(1)[0];
        ctx.bind_texture(GL_TEXTURE_2D, tex);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2801, 0x2600);
        ctx.tex_parameter(GL_TEXTURE_2D, 0x2800, 0x2600);
        let texel = [200u8, 100, 50, 255];
        ctx.tex_image_2d(GL_TEXTURE_2D, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, Some(&texel));

        let to_bytes = |v: &[f32]| -> Vec<u8> {
            let mut out = Vec::with_capacity(v.len() * 4);
            for f in v {
                out.extend_from_slice(&f.to_le_bytes());
            }
            out
        };
        let uvs: [f32; 12] = [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5];
        let back_quad: [f32; 18] = [
            -1.0, -1.0, 0.5, 1.0, -1.0, 0.5, 1.0, 1.0, 0.5, -1.0, -1.0, 0.5, 1.0, 1.0, 0.5, -1.0,
            1.0, 0.5,
        ];
        let front_quad: [f32; 18] = [
            -1.0, -1.0, -0.5, 1.0, -1.0, -0.5, 1.0, 1.0, -0.5, -1.0, -1.0, -0.5, 1.0, 1.0, -0.5,
            -1.0, 1.0, -0.5,
        ];

        ctx.gles1.texture_2d_enabled = true;
        ctx.gles1.set_client_state(GL_VERTEX_ARRAY, true);
        ctx.gles1.set_client_state(GL_TEXTURE_COORD_ARRAY, true);
        ctx.gles1_set_pointer_buffer(GL_TEXTURE_COORD_ARRAY, 2, GL_FLOAT, 8, to_bytes(&uvs));

        ctx.gles1.current_color = [0.0, 0.0, 0.0, 1.0];
        ctx.gles1
            .tex_env(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_REPLACE);
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&back_quad));
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 6);
        let center = (4 * 8 + 4) * 4;
        assert_eq!(
            &ctx.snapshot_top_down_rgba()[center..center + 4],
            &[200, 100, 50, 255]
        );

        ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        ctx.gles1
            .tex_env(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
        ctx.gles1.texture_2d_enabled = false;
        ctx.set_capability(GL_ALPHA_TEST, true);
        ctx.alpha_func(GL_GREATER, 0.5);

        ctx.gles1.current_color = [1.0, 0.0, 0.0, 0.2];
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&front_quad));
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 6);

        ctx.gles1.current_color = [0.0, 1.0, 0.0, 1.0];
        ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&back_quad));
        ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 6);
        assert_eq!(
            &ctx.snapshot_top_down_rgba()[center..center + 4],
            &[0, 255, 0, 255]
        );
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    fn assert_rgba_parity(
        label: &str,
        sw: &[u8],
        gpu: &[u8],
        max_channel_diff: i32,
        max_outlier_ratio: f32,
    ) {
        assert_eq!(sw.len(), gpu.len(), "{label}: buffer size mismatch");
        let pixels = sw.len() / 4;
        let mut outliers = 0usize;
        let mut samples = Vec::new();
        for i in 0..pixels {
            let off = i * 4;
            let mut bad = false;
            for c in 0..4 {
                if (i32::from(sw[off + c]) - i32::from(gpu[off + c])).abs() > max_channel_diff {
                    bad = true;
                    break;
                }
            }
            if bad {
                if samples.len() < 6 {
                    samples.push((i, &sw[off..off + 4], &gpu[off..off + 4]));
                }
                outliers += 1;
            }
        }
        let ratio = (outliers as f32) / (pixels.max(1) as f32);
        assert!(
            ratio <= max_outlier_ratio,
            "{label}: software vs wgpu parity mismatch ({outliers}/{pixels} = {:.2}% > {:.2}%), samples={samples:?}",
            ratio * 100.0,
            max_outlier_ratio * 100.0
        );
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    fn run_parity_scene<F>(
        width: u32,
        height: u32,
        label: &str,
        max_diff: i32,
        max_outlier_ratio: f32,
        draw: F,
    ) where
        F: Fn(&mut Gles2Context),
    {
        if super::wgpu_backend::shared_wgpu_device().is_none() {
            return;
        }
        let mut sw = Gles2Context::new_with_backend(
            width,
            height,
            super::backend::GlesBackendKind::Software,
        );
        let mut gpu =
            Gles2Context::new_with_backend(width, height, super::backend::GlesBackendKind::Gpu);
        assert!(gpu.backend.is_gpu());
        draw(&mut sw);
        draw(&mut gpu);
        let sw_rgba = sw.snapshot_top_down_rgba();
        let gpu_rgba = gpu.snapshot_top_down_rgba();
        assert_rgba_parity(label, &sw_rgba, &gpu_rgba, max_diff, max_outlier_ratio);
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    #[test]
    fn software_and_wgpu_parity_gles2_quad_blend_scissor_and_fan() {
        // cite: frameworks-base android_opengl_GLES20.cpp#glDrawArrays, glDrawElements, glScissor, glBlendFunc
        run_parity_scene(16, 16, "gles2_quad_blend_scissor", 2, 0.0, |ctx| {
            ctx.viewport(0, 0, 16, 16);
            ctx.set_clear_color(0.1, 0.2, 0.3, 1.0);
            ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            let vs = ctx.create_shader(GL_VERTEX_SHADER);
            ctx.shader_source(
                vs,
                "uniform mat4 u_mvp;\nattribute vec4 a_pos;\nattribute vec2 a_uv;\nvarying vec2 v_uv;\nvoid main() {\n  v_uv = a_uv;\n  gl_Position = u_mvp * a_pos;\n}".to_owned(),
            );
            ctx.compile_shader(vs);
            let fs = ctx.create_shader(GL_FRAGMENT_SHADER);
            ctx.shader_source(
                fs,
                "precision mediump float;\nuniform sampler2D u_tex;\nuniform vec4 u_tint;\nvarying vec2 v_uv;\nvoid main() {\n  gl_FragColor = texture2D(u_tex, v_uv) * u_tint;\n}".to_owned(),
            );
            ctx.compile_shader(fs);
            let prog = ctx.create_program();
            ctx.attach_shader(prog, vs);
            ctx.attach_shader(prog, fs);
            ctx.bind_attrib_location(prog, 0, "a_pos".to_owned());
            ctx.bind_attrib_location(prog, 1, "a_uv".to_owned());
            ctx.link_program(prog);
            ctx.use_program(prog);

            let u_mvp = ctx.get_uniform_location(prog, "u_mvp");
            let u_tex = ctx.get_uniform_location(prog, "u_tex");
            let u_tint = ctx.get_uniform_location(prog, "u_tint");
            ctx.set_uniform(
                u_mvp,
                GlslVal::Mat4([
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
                ]),
            );
            ctx.set_uniform(u_tex, GlslVal::Int(0));
            ctx.set_uniform(u_tint, GlslVal::Vec4([1.0, 1.0, 1.0, 0.5]));

            let tex = ctx.gen_textures(1)[0];
            ctx.bind_texture(GL_TEXTURE_2D, tex);
            ctx.tex_parameter(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, 0x2600);
            ctx.tex_parameter(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, 0x2600);
            let texels = [
                255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
            ];
            ctx.tex_image_2d(
                GL_TEXTURE_2D,
                2,
                2,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                Some(&texels),
            );

            let verts: [f32; 16] = [
                -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0, 0.0, 1.0,
            ];
            let mut bytes = Vec::with_capacity(verts.len() * 4);
            for v in verts {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            let vbo = ctx.gen_buffers(1)[0];
            ctx.bind_buffer(GL_ARRAY_BUFFER, vbo);
            ctx.buffer_data(GL_ARRAY_BUFFER, bytes.len(), Some(bytes));
            ctx.enable_vertex_attrib_array(0, true);
            ctx.vertex_attrib_pointer_vbo(0, 2, GL_FLOAT, false, 16, 0);
            ctx.enable_vertex_attrib_array(1, true);
            ctx.vertex_attrib_pointer_vbo(1, 2, GL_FLOAT, false, 16, 8);

            ctx.set_capability(GL_BLEND, true);
            ctx.blend_func(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            ctx.set_capability(GL_SCISSOR_TEST, true);
            ctx.scissor(2, 2, 12, 12);
            let idx_u8: [u8; 4] = [0, 1, 2, 3];
            ctx.draw_elements(GL_TRIANGLE_FAN, GL_UNSIGNED_BYTE, &idx_u8);
        });
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    #[test]
    fn software_and_wgpu_parity_gles1_clipping_depth_cull_alpha_and_tex_matrix() {
        // cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glAlphaFunc, glTexEnvf, glMatrixMode, glCullFace
        use super::gles1::{
            GL_MODELVIEW, GL_PROJECTION, GL_REPLACE, GL_TEXTURE, GL_TEXTURE_COORD_ARRAY,
            GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_VERTEX_ARRAY,
        };
        use super::raster::{GL_BACK, GL_CCW, GL_GREATER, GL_LESS};

        run_parity_scene(
            32,
            32,
            "gles1_clip_depth_cull_alpha_texmat",
            2,
            0.03,
            |ctx| {
                ctx.viewport(0, 0, 32, 32);
                ctx.set_clear_color(0.05, 0.05, 0.1, 1.0);
                ctx.clear_depthf(1.0);
                ctx.clear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
                ctx.set_capability(GL_DEPTH_TEST, true);
                ctx.depth_func(GL_LESS);
                ctx.set_capability(GL_CULL_FACE, true);
                ctx.front_face(GL_CCW);
                ctx.cull_face(GL_BACK);

                ctx.gles1.matrix_mode(GL_PROJECTION);
                ctx.gles1.load_identity();
                ctx.gles1.perspective(60.0, 1.0, 0.5, 40.0);
                ctx.gles1.matrix_mode(GL_MODELVIEW);
                ctx.gles1.load_identity();
                ctx.gles1
                    .look_at(0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0);

                let tex = ctx.gen_textures(1)[0];
                ctx.bind_texture(GL_TEXTURE_2D, tex);
                ctx.tex_parameter(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, 0x2600);
                ctx.tex_parameter(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, 0x2600);
                let pixels = [
                    240u8, 40, 40, 255, 40, 220, 40, 255, 40, 40, 240, 255, 240, 220, 40, 255,
                ];
                ctx.tex_image_2d(
                    GL_TEXTURE_2D,
                    2,
                    2,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    Some(&pixels),
                );

                let to_bytes = |v: &[f32]| -> Vec<u8> {
                    let mut out = Vec::with_capacity(v.len() * 4);
                    for f in v {
                        out.extend_from_slice(&f.to_le_bytes());
                    }
                    out
                };

                ctx.gles1.texture_2d_enabled = true;
                ctx.gles1
                    .tex_env(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_REPLACE);
                ctx.gles1.matrix_mode(GL_TEXTURE);
                ctx.gles1.load_identity();
                ctx.gles1.translatef(0.5, 0.0, 0.0);
                ctx.gles1.matrix_mode(GL_MODELVIEW);
                ctx.gles1.set_client_state(GL_VERTEX_ARRAY, true);
                ctx.gles1.set_client_state(GL_TEXTURE_COORD_ARRAY, true);

                let quad: [f32; 20] = [
                    -1.2, -1.2, 0.0, 0.0, 0.0, 1.2, -1.2, 0.0, 1.0, 0.0, 1.2, 1.2, 0.0, 1.0, 1.0,
                    -1.2, 1.2, 0.0, 0.0, 1.0,
                ];
                let vbo = ctx.gen_buffers(1)[0];
                ctx.bind_buffer(GL_ARRAY_BUFFER, vbo);
                ctx.buffer_data(GL_ARRAY_BUFFER, quad.len() * 4, Some(to_bytes(&quad)));
                ctx.gles1_set_pointer_vbo(GL_VERTEX_ARRAY, 3, GL_FLOAT, 20, 0);
                ctx.gles1_set_pointer_vbo(GL_TEXTURE_COORD_ARRAY, 2, GL_FLOAT, 20, 12);
                let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
                let mut ib = Vec::new();
                for i in indices {
                    ib.extend_from_slice(&i.to_le_bytes());
                }
                ctx.gles1_draw_elements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, 0, Some(&ib));

                ctx.gles1.texture_2d_enabled = false;
                ctx.set_capability(GL_ALPHA_TEST, true);
                ctx.alpha_func(GL_GREATER, 0.5);
                ctx.gles1.current_color = [1.0, 1.0, 1.0, 0.1];
                let discard_tri: [f32; 9] = [-1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0];
                ctx.gles1_set_pointer_buffer(
                    GL_VERTEX_ARRAY,
                    3,
                    GL_FLOAT,
                    12,
                    to_bytes(&discard_tri),
                );
                ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);

                ctx.gles1.current_color = [0.0, 1.0, 0.5, 1.0];
                let clip_tri: [f32; 9] = [-1.5, -1.5, 1.5, 1.5, -1.5, 1.5, 0.0, 1.5, 3.5];
                ctx.gles1_set_pointer_buffer(GL_VERTEX_ARRAY, 3, GL_FLOAT, 12, to_bytes(&clip_tri));
                ctx.gles1_draw_arrays(GL_TRIANGLES, 0, 3);
            },
        );
    }
}
