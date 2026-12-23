use std::collections::HashMap;
use std::sync::Arc;

use super::context::{
    ProgramObject, VertexAttribSource, VertexAttribState, GL_BYTE, GL_COLOR_BUFFER_BIT,
    GL_DEPTH_BUFFER_BIT, GL_FIXED, GL_FLOAT, GL_LINES, GL_LINE_LOOP, GL_LINE_STRIP, GL_POINTS,
    GL_SHORT, GL_TEXTURE_MAG_FILTER, GL_TEXTURE_MIN_FILTER, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
    GL_TRIANGLES, GL_TRIANGLE_FAN, GL_TRIANGLE_STRIP, GL_UNSIGNED_BYTE, GL_UNSIGNED_SHORT,
    MAX_TEXTURE_UNITS, MAX_VERTEX_ATTRIBS,
};
use super::glsl::{EvalEnv, GlslType, GlslVal};
use super::raster::{rasterize_triangle, Framebuffer, RasterState, ShadedVertex, Texture2D};
#[cfg(all(feature = "gpu", not(target_family = "wasm")))]
use super::wgpu_backend::WgpuBackend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GlesBackendKind {
    Auto,
    Gpu,
    Software,
}

impl GlesBackendKind {
    pub(crate) fn from_env() -> Self {
        match std::env::var("AESOP_FENESTRA_GLES_BACKEND")
            .ok()
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("software" | "cpu" | "sw") => Self::Software,
            Some("gpu" | "wgpu") => Self::Gpu,
            _ => Self::Auto,
        }
    }
}

pub(crate) enum DrawIndexSource<'a> {
    Arrays {
        first: usize,
        count: usize,
    },
    Elements {
        index_type: u32,
        raw_indices: &'a [u8],
    },
}

pub(crate) struct DrawRequest<'a> {
    pub(crate) program_id: u32,
    pub(crate) program: &'a ProgramObject,
    pub(crate) mode: u32,
    pub(crate) indices: DrawIndexSource<'a>,
    pub(crate) raster_state: &'a RasterState,
    pub(crate) vertex_attribs: &'a [VertexAttribState; MAX_VERTEX_ATTRIBS],
    pub(crate) buffers: &'a HashMap<u32, Vec<u8>>,
    pub(crate) bound_textures: &'a [u32; MAX_TEXTURE_UNITS],
}

pub(crate) enum GlesBackend {
    Software(SoftwareBackend),
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    LazyGpu {
        width: u32,
        height: u32,
    },
    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    Wgpu(Box<WgpuBackend>),
}

impl GlesBackend {
    pub(crate) fn new(width: u32, height: u32, kind: GlesBackendKind) -> Self {
        match kind {
            GlesBackendKind::Software => Self::Software(SoftwareBackend::new(width, height)),
            GlesBackendKind::Auto | GlesBackendKind::Gpu => {
                #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
                {
                    if width == 0 && height == 0 {
                        return Self::LazyGpu {
                            width: 0,
                            height: 0,
                        };
                    }
                    if let Some(gpu) = WgpuBackend::try_new(width, height) {
                        return Self::Wgpu(Box::new(gpu));
                    }
                }
                Self::Software(SoftwareBackend::new(width, height))
            }
        }
    }

    #[cfg(all(test, feature = "gpu", not(target_family = "wasm")))]
    pub(crate) fn is_gpu(&self) -> bool {
        matches!(self, Self::Wgpu(_) | Self::LazyGpu { .. })
    }

    #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
    pub(crate) fn flush_and_publish_direct_frame(&mut self) -> Option<(u64, u32, u32)> {
        let Self::Wgpu(gpu) = self else {
            return None;
        };
        let (tex, view, w, h) = gpu.flush_and_color_frame()?;
        let gen = super::wgpu_presenter::publish_direct_frame(tex, view, w, h);
        Some((gen, w, h))
    }

    fn ensure_initialized(&mut self) {
        #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
        if let Self::LazyGpu { width, height } = *self {
            *self = match WgpuBackend::try_new(width, height) {
                Some(gpu) => Self::Wgpu(Box::new(gpu)),
                None => Self::Software(SoftwareBackend::new(width, height)),
            };
        }
    }

    pub(crate) fn width(&self) -> u32 {
        match self {
            Self::Software(sw) => sw.framebuffer.width,
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { width, .. } => *width,
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.width(),
        }
    }

    pub(crate) fn height(&self) -> u32 {
        match self {
            Self::Software(sw) => sw.framebuffer.height,
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { height, .. } => *height,
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.height(),
        }
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => sw.framebuffer.resize(width, height),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.resize(width, height),
        }
    }

    pub(crate) fn clear(
        &mut self,
        mask: u32,
        clear_color: [f32; 4],
        clear_depth: f32,
        scissor: Option<[i32; 4]>,
    ) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => sw.clear(mask, clear_color, clear_depth, scissor),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.clear(mask, clear_color, clear_depth, scissor),
        }
    }

    pub(crate) fn snapshot_top_down_rgba(&mut self) -> Arc<[u8]> {
        match self {
            Self::Software(sw) => sw.framebuffer.snapshot_top_down_rgba(),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => Arc::from([]),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.snapshot_top_down_rgba(),
        }
    }

    pub(crate) fn on_buffer_data(&mut self, id: u32, data: &[u8]) {
        self.ensure_initialized();
        match self {
            Self::Software(_) => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.on_buffer_data(id, data),
        }
    }

    pub(crate) fn on_buffer_sub_data(&mut self, id: u32, offset: usize, data: &[u8]) {
        self.ensure_initialized();
        match self {
            Self::Software(_) => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.on_buffer_sub_data(id, offset, data),
        }
    }

    pub(crate) fn on_delete_buffer(&mut self, id: u32) {
        match self {
            Self::Software(_) => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.on_delete_buffer(id),
        }
    }

    pub(crate) fn create_texture(&mut self, id: u32) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => {
                sw.textures.entry(id).or_insert_with(Texture2D::new);
            }
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.create_texture(id),
        }
    }

    pub(crate) fn delete_texture(&mut self, id: u32) {
        match self {
            Self::Software(sw) => {
                sw.textures.remove(&id);
            }
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.delete_texture(id),
        }
    }

    pub(crate) fn tex_parameter(&mut self, id: u32, pname: u32, param: u32) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => {
                if let Some(tex) = sw.textures.get_mut(&id) {
                    match pname {
                        GL_TEXTURE_MIN_FILTER => tex.min_filter = param,
                        GL_TEXTURE_MAG_FILTER => tex.mag_filter = param,
                        GL_TEXTURE_WRAP_S => tex.wrap_s = param,
                        GL_TEXTURE_WRAP_T => tex.wrap_t = param,
                        _ => {}
                    }
                }
            }
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.tex_parameter(id, pname, param),
        }
    }

    pub(crate) fn tex_image_2d(&mut self, id: u32, width: u32, height: u32, rgba: Option<&[u8]>) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => {
                sw.textures.entry(id).or_insert_with(Texture2D::new).alloc(
                    width,
                    height,
                    rgba.map(|slice| slice.to_vec()),
                );
            }
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.tex_image_2d(id, width, height, rgba),
        }
    }

    pub(crate) fn tex_sub_image_2d(
        &mut self,
        id: u32,
        xoffset: u32,
        yoffset: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => {
                if let Some(tex) = sw.textures.get_mut(&id) {
                    tex.sub_image(xoffset, yoffset, width, height, rgba);
                }
            }
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.tex_sub_image_2d(id, xoffset, yoffset, width, height, rgba),
        }
    }

    pub(crate) fn on_program_linked(&mut self, id: u32, program: &ProgramObject) {
        self.ensure_initialized();
        match self {
            Self::Software(_) => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.on_program_linked(id, program),
        }
    }

    pub(crate) fn on_program_deleted(&mut self, id: u32) {
        match self {
            Self::Software(_) => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.on_program_deleted(id),
        }
    }

    pub(crate) fn draw(&mut self, req: &DrawRequest<'_>) {
        self.ensure_initialized();
        match self {
            Self::Software(sw) => sw.draw(req),
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::LazyGpu { .. } => {}
            #[cfg(all(feature = "gpu", not(target_family = "wasm")))]
            Self::Wgpu(gpu) => gpu.draw(req),
        }
    }
}

pub(crate) struct SoftwareBackend {
    framebuffer: Framebuffer,
    textures: HashMap<u32, Texture2D>,
}

impl SoftwareBackend {
    pub(crate) fn new(width: u32, height: u32) -> Self {
        Self {
            framebuffer: Framebuffer::new(width, height),
            textures: HashMap::new(),
        }
    }

    fn clear(
        &mut self,
        mask: u32,
        clear_color: [f32; 4],
        clear_depth: f32,
        scissor: Option<[i32; 4]>,
    ) {
        // cite: frameworks-base android_opengl_GLES20.cpp#glClear, glScissor
        if let Some([sx, sy, sw, sh]) = scissor {
            let x0 = sx.max(0).min(self.framebuffer.width as i32) as u32;
            let y0 = sy.max(0).min(self.framebuffer.height as i32) as u32;
            let x1 = sx
                .saturating_add(sw)
                .max(0)
                .min(self.framebuffer.width as i32) as u32;
            let y1 = sy
                .saturating_add(sh)
                .max(0)
                .min(self.framebuffer.height as i32) as u32;
            if x0 >= x1 || y0 >= y1 {
                return;
            }
            if mask & GL_COLOR_BUFFER_BIT != 0 {
                let [r, g, b, a] = clear_color;
                let px = [
                    (r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    (b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                ];
                let fb_w = self.framebuffer.width as usize;
                for y in y0..y1 {
                    let row = (y as usize) * fb_w;
                    for x in x0..x1 {
                        let off = (row + x as usize) * 4;
                        self.framebuffer.color[off..off + 4].copy_from_slice(&px);
                    }
                }
            }
            if mask & GL_DEPTH_BUFFER_BIT != 0 {
                let d = clear_depth.clamp(0.0, 1.0);
                let fb_w = self.framebuffer.width as usize;
                for y in y0..y1 {
                    let row = (y as usize) * fb_w;
                    self.framebuffer.depth[row + x0 as usize..row + x1 as usize].fill(d);
                }
            }
            return;
        }
        if mask & GL_COLOR_BUFFER_BIT != 0 {
            let [r, g, b, a] = clear_color;
            self.framebuffer.clear_color(r, g, b, a);
        }
        if mask & GL_DEPTH_BUFFER_BIT != 0 {
            self.framebuffer.clear_depth(clear_depth);
        }
    }

    fn draw(&mut self, req: &DrawRequest<'_>) {
        let indices: Vec<usize> = match req.indices {
            DrawIndexSource::Arrays { first, count } => {
                if count == 0 {
                    return;
                }
                (first..first + count).collect()
            }
            DrawIndexSource::Elements {
                index_type,
                raw_indices,
            } => match index_type {
                GL_UNSIGNED_BYTE => raw_indices.iter().map(|&b| usize::from(b)).collect(),
                GL_UNSIGNED_SHORT => raw_indices
                    .chunks_exact(2)
                    .map(|c| usize::from(u16::from_le_bytes([c[0], c[1]])))
                    .collect(),
                _ => return,
            },
        };
        if indices.is_empty() {
            return;
        }
        let (Some(vs_ast), Some(fs_ast)) = (&req.program.vertex_ast, &req.program.fragment_ast)
        else {
            return;
        };

        let mut uniform_map: HashMap<String, GlslVal> = HashMap::new();
        for u in &req.program.active_uniforms {
            let val = req
                .program
                .uniform_values
                .get(&u.location)
                .copied()
                .unwrap_or_else(|| u.ty.default_val());
            uniform_map.insert(u.name.clone(), val);
        }

        let tex_refs: Vec<Option<&Texture2D>> = req
            .bound_textures
            .iter()
            .map(|id| {
                if *id == 0 {
                    None
                } else {
                    self.textures.get(id)
                }
            })
            .collect();

        let mut shaded = Vec::with_capacity(indices.len());
        for &v_idx in &indices {
            let mut env = EvalEnv {
                vars: uniform_map.clone(),
                textures: &tex_refs,
                functions: &vs_ast.functions,
                discarded: false,
            };
            for attr in &req.program.active_attribs {
                let raw = read_attrib_vec4(
                    req.vertex_attribs,
                    req.buffers,
                    attr.location as usize,
                    v_idx,
                );
                let val = match attr.ty {
                    GlslType::Float => GlslVal::Float(raw[0]),
                    GlslType::Vec2 => GlslVal::Vec2([raw[0], raw[1]]),
                    GlslType::Vec3 => GlslVal::Vec3([raw[0], raw[1], raw[2]]),
                    _ => GlslVal::Vec4(raw),
                };
                env.vars.insert(attr.name.clone(), val);
            }
            env.exec_main();
            let clip_pos = env
                .vars
                .get("gl_Position")
                .copied()
                .map(GlslVal::as_vec4)
                .unwrap_or([0.0, 0.0, 0.0, 1.0]);
            let mut varyings = Vec::with_capacity(vs_ast.varyings.len());
            for v in &vs_ast.varyings {
                let dims = match v.ty {
                    GlslType::Float => 1,
                    GlslType::Vec2 => 2,
                    GlslType::Vec3 => 3,
                    _ => 4,
                };
                let val = env
                    .vars
                    .get(&v.name)
                    .copied()
                    .map(GlslVal::as_vec4)
                    .unwrap_or([0.0; 4]);
                varyings.push((v.name.clone(), val, dims));
            }
            shaded.push(ShadedVertex { clip_pos, varyings });
        }

        let fast_frag = req.program.fast_frag.as_ref();
        match req.mode {
            GL_TRIANGLES => {
                for tri in shaded.chunks_exact(3) {
                    rasterize_triangle(
                        &mut self.framebuffer,
                        &tri[0],
                        &tri[1],
                        &tri[2],
                        req.raster_state,
                        fs_ast,
                        fast_frag,
                        &uniform_map,
                        &tex_refs,
                    );
                }
            }
            GL_TRIANGLE_STRIP => {
                for i in 0..shaded.len().saturating_sub(2) {
                    let (a, b, c) = if i & 1 == 0 {
                        (&shaded[i], &shaded[i + 1], &shaded[i + 2])
                    } else {
                        (&shaded[i + 1], &shaded[i], &shaded[i + 2])
                    };
                    rasterize_triangle(
                        &mut self.framebuffer,
                        a,
                        b,
                        c,
                        req.raster_state,
                        fs_ast,
                        fast_frag,
                        &uniform_map,
                        &tex_refs,
                    );
                }
            }
            GL_TRIANGLE_FAN => {
                for i in 1..shaded.len().saturating_sub(1) {
                    rasterize_triangle(
                        &mut self.framebuffer,
                        &shaded[0],
                        &shaded[i],
                        &shaded[i + 1],
                        req.raster_state,
                        fs_ast,
                        fast_frag,
                        &uniform_map,
                        &tex_refs,
                    );
                }
            }
            GL_POINTS | GL_LINES | GL_LINE_STRIP | GL_LINE_LOOP => {
                for v in &shaded {
                    if v.clip_pos[3].abs() < 1e-6 {
                        continue;
                    }
                    let inv_w = 1.0 / v.clip_pos[3];
                    let sx = (req.raster_state.viewport[0] as f32
                        + (v.clip_pos[0] * inv_w * 0.5 + 0.5) * req.raster_state.viewport[2] as f32)
                        as i32;
                    let sy = (req.raster_state.viewport[1] as f32
                        + (v.clip_pos[1] * inv_w * 0.5 + 0.5) * req.raster_state.viewport[3] as f32)
                        as i32;
                    if sx >= 0
                        && sy >= 0
                        && (sx as u32) < self.framebuffer.width
                        && (sy as u32) < self.framebuffer.height
                    {
                        let p_idx =
                            ((sy as usize) * (self.framebuffer.width as usize) + (sx as usize)) * 4;
                        self.framebuffer.color[p_idx..p_idx + 4].copy_from_slice(&[255; 4]);
                    }
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn decode_attrib_range_f32x4(
    slot: &VertexAttribState,
    buffers: &HashMap<u32, Vec<u8>>,
    start_v: usize,
    end_v: usize,
    out: &mut Vec<u8>,
) {
    let count = end_v.saturating_sub(start_v);
    out.reserve(count * 16);
    if !slot.enabled {
        for _ in 0..count {
            out.extend_from_slice(&0.0f32.to_le_bytes());
            out.extend_from_slice(&0.0f32.to_le_bytes());
            out.extend_from_slice(&0.0f32.to_le_bytes());
            out.extend_from_slice(&1.0f32.to_le_bytes());
        }
        return;
    }
    let (bytes, base_offset): (&[u8], usize) = match &slot.source {
        VertexAttribSource::VboOffset { buffer_id, offset } => match buffers.get(buffer_id) {
            Some(buf) => (buf.as_slice(), *offset),
            None => (&[], 0),
        },
        VertexAttribSource::ClientBytes { data } => (data.as_slice(), 0),
        VertexAttribSource::None => (&[], 0),
    };
    let comp_bytes = match slot.data_type {
        GL_BYTE | GL_UNSIGNED_BYTE => 1,
        GL_SHORT | GL_UNSIGNED_SHORT => 2,
        _ => 4,
    };
    let stride = if slot.stride == 0 {
        slot.size * comp_bytes
    } else {
        slot.stride
    };
    let comps = slot.size.min(4);
    for v_idx in start_v..end_v {
        let start = base_offset.saturating_add(v_idx.saturating_mul(stride));
        let mut v = [0.0f32, 0.0, 0.0, 1.0];
        for c in 0..comps {
            let off = start + c * comp_bytes;
            v[c] = decode_attrib_component(bytes, off, slot.data_type, slot.normalized);
        }
        for c in v {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
}

#[inline]
fn decode_attrib_component(bytes: &[u8], off: usize, data_type: u32, normalized: bool) -> f32 {
    match data_type {
        GL_FLOAT => bytes
            .get(off..off + 4)
            .map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            .unwrap_or(0.0),
        GL_FIXED => bytes
            .get(off..off + 4)
            .map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 65536.0)
            .unwrap_or(0.0),
        GL_UNSIGNED_BYTE => {
            let b = *bytes.get(off).unwrap_or(&0);
            if normalized {
                f32::from(b) / 255.0
            } else {
                f32::from(b)
            }
        }
        GL_BYTE => {
            let b = *bytes.get(off).unwrap_or(&0) as i8;
            if normalized {
                (f32::from(b) / 127.0).max(-1.0)
            } else {
                f32::from(b)
            }
        }
        GL_UNSIGNED_SHORT => {
            let v = bytes
                .get(off..off + 2)
                .map(|s| u16::from_le_bytes([s[0], s[1]]))
                .unwrap_or(0);
            if normalized {
                f32::from(v) / 65535.0
            } else {
                f32::from(v)
            }
        }
        GL_SHORT => {
            let v = bytes
                .get(off..off + 2)
                .map(|s| i16::from_le_bytes([s[0], s[1]]))
                .unwrap_or(0);
            if normalized {
                (f32::from(v) / 32767.0).max(-1.0)
            } else {
                f32::from(v)
            }
        }
        _ => 0.0,
    }
}

pub(crate) fn read_attrib_vec4(
    vertex_attribs: &[VertexAttribState; MAX_VERTEX_ATTRIBS],
    buffers: &HashMap<u32, Vec<u8>>,
    index: usize,
    vertex_idx: usize,
) -> [f32; 4] {
    let Some(slot) = vertex_attribs.get(index) else {
        return [0.0, 0.0, 0.0, 1.0];
    };
    if !slot.enabled {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let (bytes, base_offset): (&[u8], usize) = match &slot.source {
        VertexAttribSource::VboOffset { buffer_id, offset } => match buffers.get(buffer_id) {
            Some(buf) => (buf.as_slice(), *offset),
            None => return [0.0, 0.0, 0.0, 1.0],
        },
        VertexAttribSource::ClientBytes { data } => (data.as_slice(), 0),
        VertexAttribSource::None => return [0.0, 0.0, 0.0, 1.0],
    };
    let comp_bytes = match slot.data_type {
        GL_BYTE | GL_UNSIGNED_BYTE => 1,
        GL_SHORT | GL_UNSIGNED_SHORT => 2,
        _ => 4,
    };
    let stride = if slot.stride == 0 {
        slot.size * comp_bytes
    } else {
        slot.stride
    };
    let start = base_offset.saturating_add(vertex_idx.saturating_mul(stride));
    let mut out = [0.0f32, 0.0, 0.0, 1.0];
    for c in 0..slot.size.min(4) {
        let off = start + c * comp_bytes;
        out[c] = decode_attrib_component(bytes, off, slot.data_type, slot.normalized);
    }
    out
}
