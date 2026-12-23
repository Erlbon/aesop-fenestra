use std::collections::HashMap;
use std::future::Future;
use std::num::NonZeroU64;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use super::backend::{DrawIndexSource, DrawRequest};
use super::context::{
    ProgramObject, VertexAttribSource, VertexAttribState, GL_BYTE, GL_COLOR_BUFFER_BIT,
    GL_DEPTH_BUFFER_BIT, GL_FLOAT, GL_LINES, GL_LINE_LOOP, GL_LINE_STRIP, GL_POINTS, GL_SHORT,
    GL_TEXTURE_MAG_FILTER, GL_TEXTURE_MIN_FILTER, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
    GL_TRIANGLES, GL_TRIANGLE_FAN, GL_TRIANGLE_STRIP, GL_UNSIGNED_BYTE, GL_UNSIGNED_SHORT,
};
use super::raster::{
    RasterState, GL_ALWAYS, GL_BACK, GL_CLAMP_TO_EDGE, GL_DST_ALPHA, GL_DST_COLOR, GL_EQUAL,
    GL_FRONT, GL_FRONT_AND_BACK, GL_GEQUAL, GL_GREATER, GL_LEQUAL, GL_LESS, GL_LINEAR,
    GL_MIRRORED_REPEAT, GL_NEAREST, GL_NEVER, GL_NOTEQUAL, GL_ONE, GL_ONE_MINUS_DST_ALPHA,
    GL_ONE_MINUS_DST_COLOR, GL_ONE_MINUS_SRC_ALPHA, GL_ONE_MINUS_SRC_COLOR, GL_REPEAT,
    GL_SRC_ALPHA, GL_SRC_COLOR, GL_ZERO,
};
use super::wgsl_codegen::{
    compile_program_to_wgsl, pack_uniform_buffer, CompiledWgslProgram, ALPHA_MODE_ALWAYS,
    ALPHA_MODE_DISABLED, ALPHA_MODE_EQUAL, ALPHA_MODE_GEQUAL, ALPHA_MODE_GREATER,
    ALPHA_MODE_LEQUAL, ALPHA_MODE_LESS, ALPHA_MODE_NEVER, ALPHA_MODE_NOTEQUAL,
};

const GL_SRC_ALPHA_SATURATE: u32 = 0x0308;
const GL_LINEAR_MIPMAP_NEAREST: u32 = 0x2701;
const GL_LINEAR_MIPMAP_LINEAR: u32 = 0x2703;

struct ThreadWaker(Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match Pin::as_mut(&mut future).poll(&mut cx) {
            Poll::Ready(val) => return val,
            Poll::Pending => thread::park(),
        }
    }
}

pub(crate) struct WgpuDevice {
    pub(crate) instance: wgpu::Instance,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) min_uniform_align: usize,
    default_texture_view: wgpu::TextureView,
    default_sampler: wgpu::Sampler,
    default_vertex_buffer: wgpu::Buffer,
}

static SHARED_WGPU_DEVICE: OnceLock<Option<Arc<WgpuDevice>>> = OnceLock::new();

pub(crate) fn shared_wgpu_device() -> Option<Arc<WgpuDevice>> {
    SHARED_WGPU_DEVICE
        .get_or_init(init_wgpu_device)
        .as_ref()
        .map(Arc::clone)
}

fn init_wgpu_device() -> Option<Arc<WgpuDevice>> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..Default::default()
    });
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))?;
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (device, queue) = block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("aesopfenestra-gles"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .ok()?;
    let min_uniform_align = device.limits().min_uniform_buffer_offset_alignment.max(256) as usize;

    let default_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wd-default-tex"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &default_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[0u8, 0, 0, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let default_texture_view = default_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let default_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("wd-default-smp"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });

    let default_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("wd-default-vbo"),
        size: 16,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut default_attr = [0u8; 16];
    default_attr[12..16].copy_from_slice(&1.0f32.to_le_bytes());
    queue.write_buffer(&default_vertex_buffer, 0, &default_attr);

    Some(Arc::new(WgpuDevice {
        instance,
        adapter,
        device,
        queue,
        min_uniform_align,
        default_texture_view,
        default_sampler,
        default_vertex_buffer,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SamplerKey {
    min_filter: u32,
    mag_filter: u32,
    wrap_s: u32,
    wrap_t: u32,
}

struct GpuBuffer {
    buffer: wgpu::Buffer,
    size: u64,
}

struct GpuTexture {
    texture: Option<wgpu::Texture>,
    view: Option<wgpu::TextureView>,
    generation: u64,
    width: u32,
    height: u32,
    min_filter: u32,
    mag_filter: u32,
    wrap_s: u32,
    wrap_t: u32,
}

impl GpuTexture {
    fn new(generation: u64) -> Self {
        Self {
            texture: None,
            view: None,
            generation,
            width: 0,
            height: 0,
            min_filter: GL_NEAREST,
            mag_filter: GL_LINEAR,
            wrap_s: GL_REPEAT,
            wrap_t: GL_REPEAT,
        }
    }

    fn sampler_key(&self) -> SamplerKey {
        SamplerKey {
            min_filter: self.min_filter,
            mag_filter: self.mag_filter,
            wrap_s: self.wrap_s,
            wrap_t: self.wrap_t,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct AttribBindingLayout {
    location: u32,
    format: wgpu::VertexFormat,
    attrib_offset: u64,
    stride: u64,
    is_instance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PipelineKey {
    program_id: u32,
    attribs: Vec<AttribBindingLayout>,
    topology: wgpu::PrimitiveTopology,
    strip_index_format: Option<wgpu::IndexFormat>,
    cull_mode: Option<wgpu::Face>,
    front_face: wgpu::FrontFace,
    depth_test: bool,
    depth_write: bool,
    depth_compare: wgpu::CompareFunction,
    blend_enabled: bool,
    blend_src_rgb: u32,
    blend_dst_rgb: u32,
    blend_src_alpha: u32,
    blend_dst_alpha: u32,
}

struct GpuProgram {
    compiled: CompiledWgslProgram,
    vs_module: wgpu::ShaderModule,
    fs_module: wgpu::ShaderModule,
    bind_group_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BindGroupKey {
    program_id: u32,
    samplers: Vec<(u64, SamplerKey)>,
}

#[derive(Clone)]
enum VertexStreamSource {
    Vbo {
        buffer_id: u32,
        offset: u64,
        size: u64,
    },
    Staging {
        offset: u64,
        size: u64,
    },
    DefaultAttr,
}

enum IndexStreamSource {
    None {
        first: u32,
        count: u32,
    },
    Staging {
        offset: u64,
        size: u64,
        format: wgpu::IndexFormat,
        count: u32,
    },
}

struct RecordedDraw {
    pipeline_key: PipelineKey,
    bind_group_key: BindGroupKey,
    uniform_offset: u32,
    vertex_streams: Vec<VertexStreamSource>,
    index_stream: IndexStreamSource,
    viewport: [f32; 6],
    scissor: [u32; 4],
}

enum RecordedOp {
    Clear {
        color: Option<[f64; 4]>,
        depth: Option<f32>,
    },
    Draw(RecordedDraw),
}

pub(crate) struct WgpuBackend {
    gpu: Arc<WgpuDevice>,
    width: u32,
    height: u32,
    color_texture: Option<Arc<wgpu::Texture>>,
    color_view: Option<Arc<wgpu::TextureView>>,
    depth_texture: Option<wgpu::Texture>,
    depth_view: Option<wgpu::TextureView>,
    readback_buffer: Option<(wgpu::Buffer, u32, u32)>,
    buffers: HashMap<u32, GpuBuffer>,
    textures: HashMap<u32, GpuTexture>,
    next_tex_gen: u64,
    samplers: HashMap<SamplerKey, wgpu::Sampler>,
    programs: HashMap<u32, GpuProgram>,
    bind_groups: HashMap<BindGroupKey, wgpu::BindGroup>,
    uniform_arena: Option<(wgpu::Buffer, usize)>,
    vertex_arena: Option<(wgpu::Buffer, usize)>,
    index_arena: Option<(wgpu::Buffer, usize)>,
    uniform_staging: Vec<u8>,
    uniform_scratch: Vec<u8>,
    vertex_staging: Vec<u8>,
    index_staging: Vec<u8>,
    pending_ops: Vec<RecordedOp>,
    scissor_clear_program: Option<(
        wgpu::ShaderModule,
        wgpu::BindGroupLayout,
        wgpu::PipelineLayout,
    )>,
    scissor_clear_pipelines: HashMap<(bool, bool), wgpu::RenderPipeline>,
}

impl WgpuBackend {
    pub(crate) fn try_new(width: u32, height: u32) -> Option<Self> {
        let gpu = shared_wgpu_device()?;
        let mut backend = Self {
            gpu,
            width: 0,
            height: 0,
            color_texture: None,
            color_view: None,
            depth_texture: None,
            depth_view: None,
            readback_buffer: None,
            buffers: HashMap::new(),
            textures: HashMap::new(),
            next_tex_gen: 1,
            samplers: HashMap::new(),
            programs: HashMap::new(),
            bind_groups: HashMap::new(),
            uniform_arena: None,
            vertex_arena: None,
            index_arena: None,
            uniform_staging: Vec::new(),
            uniform_scratch: Vec::new(),
            vertex_staging: Vec::new(),
            index_staging: Vec::new(),
            pending_ops: Vec::new(),
            scissor_clear_program: None,
            scissor_clear_pipelines: HashMap::new(),
        };
        if width > 0 && height > 0 {
            backend.resize(width, height);
        }
        Some(backend)
    }

    pub(crate) fn width(&self) -> u32 {
        self.width
    }

    pub(crate) fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn flush_and_color_frame(
        &mut self,
    ) -> Option<(Arc<wgpu::Texture>, Arc<wgpu::TextureView>, u32, u32)> {
        self.flush();
        match (&self.color_texture, &self.color_view) {
            (Some(tex), Some(view)) => {
                Some((Arc::clone(tex), Arc::clone(view), self.width, self.height))
            }
            _ => None,
        }
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.width == width && self.height == height && self.color_texture.is_some() {
            return;
        }
        self.pending_ops.clear();
        self.uniform_staging.clear();
        self.vertex_staging.clear();
        self.index_staging.clear();

        self.width = width;
        self.height = height;
        let color_tex = Arc::new(self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wd-fb-color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }));
        let color_view = Arc::new(color_tex.create_view(&wgpu::TextureViewDescriptor::default()));

        let depth_tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wd-fb-depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        self.color_texture = Some(color_tex);
        self.color_view = Some(color_view);
        self.depth_texture = Some(depth_tex);
        self.depth_view = Some(depth_view);
        self.readback_buffer = None;

        self.pending_ops.push(RecordedOp::Clear {
            color: Some([0.0, 0.0, 0.0, 0.0]),
            depth: Some(1.0),
        });
    }

    pub(crate) fn clear(
        &mut self,
        mask: u32,
        clear_color: [f32; 4],
        clear_depth: f32,
        scissor: Option<[i32; 4]>,
    ) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let clear_c = (mask & GL_COLOR_BUFFER_BIT) != 0;
        let clear_d = (mask & GL_DEPTH_BUFFER_BIT) != 0;
        if !clear_c && !clear_d {
            return;
        }
        if let Some(sc) = scissor {
            let clamped = clamp_scissor_top_left(sc, self.width, self.height);
            let is_full = clamped == [0, 0, self.width, self.height];
            if !is_full {
                if clamped[2] == 0 || clamped[3] == 0 {
                    return;
                }
                self.flush();
                self.execute_scissored_clear(clear_c, clear_d, clear_color, clear_depth, clamped);
                return;
            }
        }
        let color = clear_c.then_some([
            f64::from(clear_color[0].clamp(0.0, 1.0)),
            f64::from(clear_color[1].clamp(0.0, 1.0)),
            f64::from(clear_color[2].clamp(0.0, 1.0)),
            f64::from(clear_color[3].clamp(0.0, 1.0)),
        ]);
        let depth = clear_d.then_some(clear_depth.clamp(0.0, 1.0));
        self.pending_ops.push(RecordedOp::Clear { color, depth });
    }

    fn execute_scissored_clear(
        &mut self,
        clear_c: bool,
        clear_d: bool,
        clear_color: [f32; 4],
        clear_depth: f32,
        scissor: [u32; 4],
    ) {
        let (Some(color_view), Some(depth_view)) = (&self.color_view, &self.depth_view) else {
            return;
        };
        if self.scissor_clear_program.is_none() {
            let wgsl = "struct ClearU { color: vec4<f32>, depth: vec4<f32> }\n\
                @group(0) @binding(0) var<uniform> u: ClearU;\n\
                @vertex fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {\n\
                  var pos = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));\n\
                  return vec4<f32>(pos[vid], u.depth.x, 1.0);\n\
                }\n\
                @fragment fn fs_main() -> @location(0) vec4<f32> { return u.color; }\n";
            let module = self
                .gpu
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("wd-scissor-clear"),
                    source: wgpu::ShaderSource::Wgsl(wgsl.into()),
                });
            let bgl = self
                .gpu
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("wd-scissor-clear-bgl"),
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(32),
                        },
                        count: None,
                    }],
                });
            let pl = self
                .gpu
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("wd-scissor-clear-pl"),
                    bind_group_layouts: &[&bgl],
                    push_constant_ranges: &[],
                });
            self.scissor_clear_program = Some((module, bgl, pl));
        }
        let (module, bgl, pl) = self.scissor_clear_program.as_ref().unwrap();
        let pipeline = self
            .scissor_clear_pipelines
            .entry((clear_c, clear_d))
            .or_insert_with(|| {
                self.gpu
                    .device
                    .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("wd-scissor-clear-pipe"),
                        layout: Some(pl),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some("vs_main"),
                            compilation_options: wgpu::PipelineCompilationOptions::default(),
                            buffers: &[],
                        },
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some("fs_main"),
                            compilation_options: wgpu::PipelineCompilationOptions::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba8Unorm,
                                blend: None,
                                write_mask: if clear_c {
                                    wgpu::ColorWrites::ALL
                                } else {
                                    wgpu::ColorWrites::empty()
                                },
                            })],
                        }),
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: wgpu::TextureFormat::Depth32Float,
                            depth_write_enabled: clear_d,
                            depth_compare: wgpu::CompareFunction::Always,
                            stencil: wgpu::StencilState::default(),
                            bias: wgpu::DepthBiasState::default(),
                        }),
                        multisample: wgpu::MultisampleState::default(),
                        multiview: None,
                        cache: None,
                    })
            });

        let mut bytes = [0u8; 32];
        for (i, c) in clear_color.into_iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&c.clamp(0.0, 1.0).to_le_bytes());
        }
        bytes[16..20].copy_from_slice(&clear_depth.clamp(0.0, 1.0).to_le_bytes());
        let ubuf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wd-scissor-clear-u"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.gpu.queue.write_buffer(&ubuf, 0, &bytes);
        let bg = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                }],
            });

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.queue.submit(Some(encoder.finish()));
    }

    pub(crate) fn on_buffer_data(&mut self, id: u32, data: &[u8]) {
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        let padded_len = align_up(data.len().max(4), 4) as u64;
        let alloc_len = padded_len.saturating_add(64);
        let recreate = self
            .buffers
            .get(&id)
            .map(|b| b.size < padded_len)
            .unwrap_or(true);
        if recreate {
            let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wd-vbo"),
                size: alloc_len,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::INDEX
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.buffers.insert(
                id,
                GpuBuffer {
                    buffer,
                    size: alloc_len,
                },
            );
        }
        if let Some(gpu_buf) = self.buffers.get(&id) {
            if !data.is_empty() {
                if data.len() % 4 == 0 {
                    self.gpu.queue.write_buffer(&gpu_buf.buffer, 0, data);
                } else {
                    let mut padded = data.to_vec();
                    padded.resize(align_up(data.len(), 4), 0);
                    self.gpu.queue.write_buffer(&gpu_buf.buffer, 0, &padded);
                }
            }
        }
    }

    pub(crate) fn on_buffer_sub_data(&mut self, id: u32, offset: usize, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        if let Some(gpu_buf) = self.buffers.get(&id) {
            if offset % 4 == 0
                && data.len() % 4 == 0
                && (offset + data.len()) as u64 <= gpu_buf.size
            {
                self.gpu
                    .queue
                    .write_buffer(&gpu_buf.buffer, offset as u64, data);
            } else {
                let aligned_off = offset & !3;
                let end = align_up(offset + data.len(), 4);
                if (end as u64) <= gpu_buf.size {
                    let mut tmp = vec![0u8; end - aligned_off];
                    let rel = offset - aligned_off;
                    tmp[rel..rel + data.len()].copy_from_slice(data);
                    self.gpu
                        .queue
                        .write_buffer(&gpu_buf.buffer, aligned_off as u64, &tmp);
                }
            }
        }
    }

    pub(crate) fn on_delete_buffer(&mut self, id: u32) {
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        self.buffers.remove(&id);
    }

    pub(crate) fn create_texture(&mut self, id: u32) {
        let gen = self.alloc_tex_gen();
        self.textures
            .entry(id)
            .or_insert_with(|| GpuTexture::new(gen));
    }

    pub(crate) fn delete_texture(&mut self, id: u32) {
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        self.textures.remove(&id);
        self.bind_groups.clear();
    }

    pub(crate) fn tex_parameter(&mut self, id: u32, pname: u32, param: u32) {
        if let Some(tex) = self.textures.get_mut(&id) {
            match pname {
                GL_TEXTURE_MIN_FILTER => tex.min_filter = param,
                GL_TEXTURE_MAG_FILTER => tex.mag_filter = param,
                GL_TEXTURE_WRAP_S => tex.wrap_s = param,
                GL_TEXTURE_WRAP_T => tex.wrap_t = param,
                _ => {}
            }
        }
    }

    pub(crate) fn tex_image_2d(&mut self, id: u32, width: u32, height: u32, rgba: Option<&[u8]>) {
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        let gen = self.alloc_tex_gen();
        let entry = self
            .textures
            .entry(id)
            .or_insert_with(|| GpuTexture::new(gen));
        if width == 0 || height == 0 {
            entry.texture = None;
            entry.view = None;
            entry.width = 0;
            entry.height = 0;
            entry.generation = gen;
            self.bind_groups.clear();
            return;
        }
        let recreate = entry.texture.is_none() || entry.width != width || entry.height != height;
        if recreate {
            let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("wd-tex2d"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            entry.texture = Some(tex);
            entry.view = Some(view);
            entry.width = width;
            entry.height = height;
            entry.generation = gen;
            self.bind_groups.clear();
        }
        let expected = (width as usize) * (height as usize) * 4;
        let owned_zero;
        let upload = match rgba {
            Some(slice) if slice.len() >= expected => &slice[..expected],
            Some(slice) => {
                let mut padded = slice.to_vec();
                padded.resize(expected, 0);
                owned_zero = padded;
                &owned_zero
            }
            None => {
                owned_zero = vec![0u8; expected];
                &owned_zero
            }
        };
        if let Some(tex) = &entry.texture {
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                upload,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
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
        if width == 0 || height == 0 {
            return;
        }
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        let Some(entry) = self.textures.get(&id) else {
            return;
        };
        let Some(tex) = &entry.texture else {
            return;
        };
        let copy_w = width.min(entry.width.saturating_sub(xoffset));
        let copy_h = height.min(entry.height.saturating_sub(yoffset));
        if copy_w == 0 || copy_h == 0 {
            return;
        }
        let expected = (width as usize) * (height as usize) * 4;
        if rgba.len() < expected {
            return;
        }
        self.gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: xoffset,
                    y: yoffset,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..expected],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width: copy_w,
                height: copy_h,
                depth_or_array_layers: 1,
            },
        );
    }

    pub(crate) fn on_program_linked(&mut self, id: u32, program: &ProgramObject) {
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        self.bind_groups.retain(|k, _| k.program_id != id);
        let Ok(compiled) = compile_program_to_wgsl(program) else {
            self.programs.remove(&id);
            return;
        };

        let vs_module = self
            .gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("wd-vs"),
                source: wgpu::ShaderSource::Wgsl(compiled.vertex_wgsl.as_str().into()),
            });
        let fs_module = self
            .gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("wd-fs"),
                source: wgpu::ShaderSource::Wgsl(compiled.fragment_wgsl.as_str().into()),
            });

        let mut entries = Vec::with_capacity(1 + compiled.samplers.len() * 2);
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(compiled.uniform_buffer_size as u64),
            },
            count: None,
        });
        for s in &compiled.samplers {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: s.texture_binding,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: s.sampler_binding,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            });
        }
        let bind_group_layout =
            self.gpu
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("wd-prog-bgl"),
                    entries: &entries,
                });
        let pipeline_layout =
            self.gpu
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("wd-prog-pl"),
                    bind_group_layouts: &[&bind_group_layout],
                    push_constant_ranges: &[],
                });

        self.programs.insert(
            id,
            GpuProgram {
                compiled,
                vs_module,
                fs_module,
                bind_group_layout,
                pipeline_layout,
                pipelines: HashMap::new(),
            },
        );
    }

    pub(crate) fn on_program_deleted(&mut self, id: u32) {
        if !self.pending_ops.is_empty() {
            self.flush();
        }
        self.programs.remove(&id);
        self.bind_groups.retain(|k, _| k.program_id != id);
    }

    pub(crate) fn draw(&mut self, req: &DrawRequest<'_>) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        if !self.programs.contains_key(&req.program_id) {
            self.on_program_linked(req.program_id, req.program);
        }
        if !self.programs.contains_key(&req.program_id) {
            return;
        }

        let is_triangle_mode =
            matches!(req.mode, GL_TRIANGLES | GL_TRIANGLE_STRIP | GL_TRIANGLE_FAN);
        if is_triangle_mode
            && req.raster_state.cull_enabled
            && req.raster_state.cull_mode == GL_FRONT_AND_BACK
        {
            return;
        }

        let Some(viewport) = compute_wgpu_viewport(req.raster_state, self.width, self.height)
        else {
            return;
        };
        let scissor = if req.raster_state.scissor_enabled {
            let sc = clamp_scissor_top_left(req.raster_state.scissor, self.width, self.height);
            if sc[2] == 0 || sc[3] == 0 {
                return;
            }
            sc
        } else {
            [0, 0, self.width, self.height]
        };

        let (topology, strip_index_format, index_stream, max_vertex_idx) =
            match self.prepare_indices(req.mode, &req.indices) {
                Some(prepared) => prepared,
                None => return,
            };

        let alpha_mode = if req.raster_state.alpha_test {
            gl_alpha_func_to_mode(req.raster_state.alpha_func)
        } else {
            ALPHA_MODE_DISABLED
        };
        let Some(gpu_prog) = self.programs.get(&req.program_id) else {
            return;
        };
        pack_uniform_buffer(
            &gpu_prog.compiled,
            req.program,
            alpha_mode,
            req.raster_state.alpha_ref,
            self.width,
            self.height,
            &mut self.uniform_scratch,
        );
        let align = self.gpu.min_uniform_align;
        let uniform_offset = align_up(self.uniform_staging.len(), align);
        self.uniform_staging.resize(uniform_offset, 0);
        self.uniform_staging
            .extend_from_slice(&self.uniform_scratch);
        let padded_end = align_up(self.uniform_staging.len(), align);
        self.uniform_staging.resize(padded_end, 0);

        let mut sampler_entries = Vec::with_capacity(gpu_prog.compiled.samplers.len());
        for s in &gpu_prog.compiled.samplers {
            let unit = req
                .program
                .uniform_values
                .get(&s.location)
                .copied()
                .map(|v| v.as_i32().max(0) as usize)
                .unwrap_or(0);
            let tex_id = req.bound_textures.get(unit).copied().unwrap_or(0);
            if let Some(tex) = self.textures.get(&tex_id) {
                if tex.view.is_some() {
                    sampler_entries.push((tex.generation, tex.sampler_key()));
                    continue;
                }
            }
            sampler_entries.push((
                0,
                SamplerKey {
                    min_filter: GL_NEAREST,
                    mag_filter: GL_LINEAR,
                    wrap_s: GL_REPEAT,
                    wrap_t: GL_REPEAT,
                },
            ));
        }

        let mut attribs_layout = Vec::with_capacity(req.program.active_attribs.len());
        let mut vertex_streams = Vec::with_capacity(req.program.active_attribs.len());
        let vertex_count_needed = max_vertex_idx.saturating_add(1);

        for attr in &req.program.active_attribs {
            let loc = attr.location;
            let slot = req
                .vertex_attribs
                .get(loc as usize)
                .cloned()
                .unwrap_or_default();
            if !slot.enabled {
                attribs_layout.push(AttribBindingLayout {
                    location: loc,
                    format: wgpu::VertexFormat::Float32x4,
                    attrib_offset: 0,
                    stride: 16,
                    is_instance: true,
                });
                vertex_streams.push(VertexStreamSource::DefaultAttr);
                continue;
            }
            if let Some((fmt, stride, elem_bytes)) = direct_vertex_format(&slot) {
                let min_span = vertex_count_needed
                    .saturating_sub(1)
                    .saturating_mul(stride as usize)
                    .saturating_add(elem_bytes);
                match &slot.source {
                    VertexAttribSource::VboOffset { buffer_id, offset } => {
                        if let Some(gpu_buf) = self.buffers.get(buffer_id) {
                            let attr_off = (*offset as u64) % stride;
                            let base_off = (*offset as u64) - attr_off;
                            let full_span = (vertex_count_needed as u64).saturating_mul(stride);
                            let needed_bytes = base_off.saturating_add(full_span);
                            if (base_off % 4 == 0)
                                && (attr_off % 4 == 0)
                                && needed_bytes <= gpu_buf.size
                            {
                                attribs_layout.push(AttribBindingLayout {
                                    location: loc,
                                    format: fmt,
                                    attrib_offset: attr_off,
                                    stride,
                                    is_instance: false,
                                });
                                vertex_streams.push(VertexStreamSource::Vbo {
                                    buffer_id: *buffer_id,
                                    offset: base_off,
                                    size: gpu_buf.size - base_off,
                                });
                                continue;
                            }
                        }
                    }
                    VertexAttribSource::ClientBytes { data } => {
                        if !data.is_empty() && min_span <= data.len() {
                            let full_span = vertex_count_needed.saturating_mul(stride as usize);
                            let copy_len = full_span.min(data.len());
                            let off = align_up(self.vertex_staging.len(), 4);
                            self.vertex_staging.resize(off, 0);
                            self.vertex_staging.extend_from_slice(&data[..copy_len]);
                            let aligned_end = align_up(off + full_span.max(min_span), 4);
                            self.vertex_staging.resize(aligned_end, 0);
                            attribs_layout.push(AttribBindingLayout {
                                location: loc,
                                format: fmt,
                                attrib_offset: 0,
                                stride,
                                is_instance: false,
                            });
                            vertex_streams.push(VertexStreamSource::Staging {
                                offset: off as u64,
                                size: (aligned_end - off) as u64,
                            });
                            continue;
                        }
                    }
                    VertexAttribSource::None => {}
                }
            }

            let off = align_up(self.vertex_staging.len(), 4);
            self.vertex_staging.resize(off, 0);
            super::backend::decode_attrib_range_f32x4(
                &slot,
                req.buffers,
                0,
                vertex_count_needed,
                &mut self.vertex_staging,
            );
            let size = (self.vertex_staging.len() - off) as u64;
            attribs_layout.push(AttribBindingLayout {
                location: loc,
                format: wgpu::VertexFormat::Float32x4,
                attrib_offset: 0,
                stride: 16,
                is_instance: false,
            });
            vertex_streams.push(VertexStreamSource::Staging {
                offset: off as u64,
                size,
            });
        }

        let cull_mode = if is_triangle_mode && req.raster_state.cull_enabled {
            match req.raster_state.cull_mode {
                GL_FRONT => Some(wgpu::Face::Front),
                GL_BACK => Some(wgpu::Face::Back),
                _ => Some(wgpu::Face::Back),
            }
        } else {
            None
        };
        let front_face = if req.raster_state.front_face_ccw {
            wgpu::FrontFace::Ccw
        } else {
            wgpu::FrontFace::Cw
        };
        let depth_compare = if req.raster_state.depth_test {
            gl_compare_to_wgpu(req.raster_state.depth_func)
        } else {
            wgpu::CompareFunction::Always
        };
        let depth_write = req.raster_state.depth_test && req.raster_state.depth_mask;

        let pipeline_key = PipelineKey {
            program_id: req.program_id,
            attribs: attribs_layout,
            topology,
            strip_index_format,
            cull_mode,
            front_face,
            depth_test: req.raster_state.depth_test,
            depth_write,
            depth_compare,
            blend_enabled: req.raster_state.blend_enabled,
            blend_src_rgb: req.raster_state.blend_src_rgb,
            blend_dst_rgb: req.raster_state.blend_dst_rgb,
            blend_src_alpha: req.raster_state.blend_src_alpha,
            blend_dst_alpha: req.raster_state.blend_dst_alpha,
        };
        let bind_group_key = BindGroupKey {
            program_id: req.program_id,
            samplers: sampler_entries,
        };

        self.pending_ops.push(RecordedOp::Draw(RecordedDraw {
            pipeline_key,
            bind_group_key,
            uniform_offset: uniform_offset as u32,
            vertex_streams,
            index_stream,
            viewport,
            scissor,
        }));
    }

    fn prepare_indices(
        &mut self,
        mode: u32,
        indices: &DrawIndexSource<'_>,
    ) -> Option<(
        wgpu::PrimitiveTopology,
        Option<wgpu::IndexFormat>,
        IndexStreamSource,
        usize,
    )> {
        match indices {
            DrawIndexSource::Arrays { first, count } => {
                if *count == 0 {
                    return None;
                }
                let max_v = first.saturating_add(*count).saturating_sub(1);
                match mode {
                    GL_TRIANGLES => Some((
                        wgpu::PrimitiveTopology::TriangleList,
                        None,
                        IndexStreamSource::None {
                            first: *first as u32,
                            count: (*count - (*count % 3)) as u32,
                        },
                        max_v,
                    )),
                    GL_TRIANGLE_STRIP => {
                        if *count < 3 {
                            return None;
                        }
                        Some((
                            wgpu::PrimitiveTopology::TriangleStrip,
                            None,
                            IndexStreamSource::None {
                                first: *first as u32,
                                count: *count as u32,
                            },
                            max_v,
                        ))
                    }
                    GL_TRIANGLE_FAN => {
                        if *count < 3 {
                            return None;
                        }
                        let off = align_up(self.index_staging.len(), 4);
                        self.index_staging.resize(off, 0);
                        let use_u32 = max_v > u16::MAX as usize;
                        let mut idx_count = 0u32;
                        for i in 1..(*count - 1) {
                            let tri = [*first, *first + i, *first + i + 1];
                            if use_u32 {
                                for v in tri {
                                    self.index_staging
                                        .extend_from_slice(&(v as u32).to_le_bytes());
                                }
                            } else {
                                for v in tri {
                                    self.index_staging
                                        .extend_from_slice(&(v as u16).to_le_bytes());
                                }
                            }
                            idx_count += 3;
                        }
                        let end = align_up(self.index_staging.len(), 4);
                        self.index_staging.resize(end, 0);
                        let fmt = if use_u32 {
                            wgpu::IndexFormat::Uint32
                        } else {
                            wgpu::IndexFormat::Uint16
                        };
                        Some((
                            wgpu::PrimitiveTopology::TriangleList,
                            None,
                            IndexStreamSource::Staging {
                                offset: off as u64,
                                size: (end - off) as u64,
                                format: fmt,
                                count: idx_count,
                            },
                            max_v,
                        ))
                    }
                    GL_POINTS => Some((
                        wgpu::PrimitiveTopology::PointList,
                        None,
                        IndexStreamSource::None {
                            first: *first as u32,
                            count: *count as u32,
                        },
                        max_v,
                    )),
                    GL_LINES => Some((
                        wgpu::PrimitiveTopology::LineList,
                        None,
                        IndexStreamSource::None {
                            first: *first as u32,
                            count: (*count - (*count % 2)) as u32,
                        },
                        max_v,
                    )),
                    GL_LINE_STRIP => Some((
                        wgpu::PrimitiveTopology::LineStrip,
                        None,
                        IndexStreamSource::None {
                            first: *first as u32,
                            count: *count as u32,
                        },
                        max_v,
                    )),
                    GL_LINE_LOOP => {
                        if *count < 2 {
                            return None;
                        }
                        let off = align_up(self.index_staging.len(), 4);
                        self.index_staging.resize(off, 0);
                        for i in 0..*count {
                            self.index_staging
                                .extend_from_slice(&((*first + i) as u32).to_le_bytes());
                        }
                        self.index_staging
                            .extend_from_slice(&(*first as u32).to_le_bytes());
                        let end = align_up(self.index_staging.len(), 4);
                        self.index_staging.resize(end, 0);
                        Some((
                            wgpu::PrimitiveTopology::LineStrip,
                            Some(wgpu::IndexFormat::Uint32),
                            IndexStreamSource::Staging {
                                offset: off as u64,
                                size: (end - off) as u64,
                                format: wgpu::IndexFormat::Uint32,
                                count: (*count + 1) as u32,
                            },
                            max_v,
                        ))
                    }
                    _ => None,
                }
            }
            DrawIndexSource::Elements {
                index_type,
                raw_indices,
            } => {
                let mut u16_indices: Vec<u16> = match *index_type {
                    GL_UNSIGNED_BYTE => raw_indices.iter().map(|&b| u16::from(b)).collect(),
                    GL_UNSIGNED_SHORT => raw_indices
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect(),
                    _ => return None,
                };
                if u16_indices.is_empty() {
                    return None;
                }
                let max_v = u16_indices.iter().copied().max().unwrap_or(0) as usize;
                let (topology, strip_fmt) = match mode {
                    GL_TRIANGLES => {
                        let n = u16_indices.len() - (u16_indices.len() % 3);
                        u16_indices.truncate(n);
                        (wgpu::PrimitiveTopology::TriangleList, None)
                    }
                    GL_TRIANGLE_STRIP => {
                        if u16_indices.len() < 3 {
                            return None;
                        }
                        (
                            wgpu::PrimitiveTopology::TriangleStrip,
                            Some(wgpu::IndexFormat::Uint16),
                        )
                    }
                    GL_TRIANGLE_FAN => {
                        if u16_indices.len() < 3 {
                            return None;
                        }
                        let mut expanded = Vec::with_capacity((u16_indices.len() - 2) * 3);
                        let v0 = u16_indices[0];
                        for i in 1..(u16_indices.len() - 1) {
                            expanded.push(v0);
                            expanded.push(u16_indices[i]);
                            expanded.push(u16_indices[i + 1]);
                        }
                        u16_indices = expanded;
                        (wgpu::PrimitiveTopology::TriangleList, None)
                    }
                    GL_POINTS => (wgpu::PrimitiveTopology::PointList, None),
                    GL_LINES => {
                        let n = u16_indices.len() - (u16_indices.len() % 2);
                        u16_indices.truncate(n);
                        (wgpu::PrimitiveTopology::LineList, None)
                    }
                    GL_LINE_STRIP => (
                        wgpu::PrimitiveTopology::LineStrip,
                        Some(wgpu::IndexFormat::Uint16),
                    ),
                    GL_LINE_LOOP => {
                        if u16_indices.len() < 2 {
                            return None;
                        }
                        let first = u16_indices[0];
                        u16_indices.push(first);
                        (
                            wgpu::PrimitiveTopology::LineStrip,
                            Some(wgpu::IndexFormat::Uint16),
                        )
                    }
                    _ => return None,
                };
                if u16_indices.is_empty() {
                    return None;
                }
                let off = align_up(self.index_staging.len(), 4);
                self.index_staging.resize(off, 0);
                for idx in &u16_indices {
                    self.index_staging.extend_from_slice(&idx.to_le_bytes());
                }
                let end = align_up(self.index_staging.len(), 4);
                self.index_staging.resize(end, 0);
                Some((
                    topology,
                    strip_fmt,
                    IndexStreamSource::Staging {
                        offset: off as u64,
                        size: (end - off) as u64,
                        format: wgpu::IndexFormat::Uint16,
                        count: u16_indices.len() as u32,
                    },
                    max_v,
                ))
            }
        }
    }

    pub(crate) fn flush(&mut self) {
        if self.pending_ops.is_empty() {
            return;
        }
        if self.color_view.is_none() || self.depth_view.is_none() {
            self.pending_ops.clear();
            self.uniform_staging.clear();
            self.vertex_staging.clear();
            self.index_staging.clear();
            return;
        }

        if !self.uniform_staging.is_empty() {
            let needed = align_up(self.uniform_staging.len(), self.gpu.min_uniform_align);
            let realloc = self
                .uniform_arena
                .as_ref()
                .map(|(_, cap)| *cap < needed)
                .unwrap_or(true);
            if realloc {
                let cap = needed.next_power_of_two().max(65536);
                let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("wd-uniform-arena"),
                    size: cap as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.uniform_arena = Some((buf, cap));
                self.bind_groups.clear();
            }
            if let Some((buf, _)) = &self.uniform_arena {
                self.gpu.queue.write_buffer(buf, 0, &self.uniform_staging);
            }
        }
        if !self.vertex_staging.is_empty() {
            let needed = align_up(self.vertex_staging.len(), 4);
            let realloc = self
                .vertex_arena
                .as_ref()
                .map(|(_, cap)| *cap < needed)
                .unwrap_or(true);
            if realloc {
                let cap = needed.next_power_of_two().max(65536);
                let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("wd-vertex-arena"),
                    size: cap as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.vertex_arena = Some((buf, cap));
            }
            if let Some((buf, _)) = &self.vertex_arena {
                self.gpu.queue.write_buffer(buf, 0, &self.vertex_staging);
            }
        }
        if !self.index_staging.is_empty() {
            let needed = align_up(self.index_staging.len(), 4);
            let realloc = self
                .index_arena
                .as_ref()
                .map(|(_, cap)| *cap < needed)
                .unwrap_or(true);
            if realloc {
                let cap = needed.next_power_of_two().max(16384);
                let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("wd-index-arena"),
                    size: cap as u64,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.index_arena = Some((buf, cap));
            }
            if let Some((buf, _)) = &self.index_arena {
                self.gpu.queue.write_buffer(buf, 0, &self.index_staging);
            }
        }

        let ops = std::mem::take(&mut self.pending_ops);
        for op in &ops {
            if let RecordedOp::Draw(draw) = op {
                self.ensure_pipeline(&draw.pipeline_key);
                self.ensure_bind_group(&draw.bind_group_key);
            }
        }

        let (Some(color_view), Some(depth_view)) = (&self.color_view, &self.depth_view) else {
            return;
        };

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        let mut idx = 0usize;
        while idx < ops.len() {
            let mut color_load = wgpu::LoadOp::Load;
            let mut depth_load = wgpu::LoadOp::Load;
            while idx < ops.len() {
                if let RecordedOp::Clear { color, depth } = &ops[idx] {
                    if let Some([r, g, b, a]) = color {
                        color_load = wgpu::LoadOp::Clear(wgpu::Color {
                            r: *r,
                            g: *g,
                            b: *b,
                            a: *a,
                        });
                    }
                    if let Some(d) = depth {
                        depth_load = wgpu::LoadOp::Clear(*d);
                    }
                    idx += 1;
                } else {
                    break;
                }
            }

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: color_load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: depth_load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            while idx < ops.len() {
                let RecordedOp::Draw(draw) = &ops[idx] else {
                    break;
                };
                idx += 1;
                let Some(prog) = self.programs.get(&draw.pipeline_key.program_id) else {
                    continue;
                };
                let Some(pipeline) = prog.pipelines.get(&draw.pipeline_key) else {
                    continue;
                };
                let Some(bg) = self.bind_groups.get(&draw.bind_group_key) else {
                    continue;
                };

                pass.set_viewport(
                    draw.viewport[0],
                    draw.viewport[1],
                    draw.viewport[2],
                    draw.viewport[3],
                    draw.viewport[4],
                    draw.viewport[5],
                );
                pass.set_scissor_rect(
                    draw.scissor[0],
                    draw.scissor[1],
                    draw.scissor[2],
                    draw.scissor[3],
                );
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bg, &[draw.uniform_offset]);

                let mut valid_streams = true;
                for (slot_i, stream) in draw.vertex_streams.iter().enumerate() {
                    match stream {
                        VertexStreamSource::Vbo {
                            buffer_id,
                            offset,
                            size,
                        } => {
                            if let Some(gpu_buf) = self.buffers.get(buffer_id) {
                                pass.set_vertex_buffer(
                                    slot_i as u32,
                                    gpu_buf.buffer.slice(*offset..*offset + *size),
                                );
                            } else {
                                valid_streams = false;
                                break;
                            }
                        }
                        VertexStreamSource::Staging { offset, size } => {
                            if let Some((buf, _)) = &self.vertex_arena {
                                pass.set_vertex_buffer(
                                    slot_i as u32,
                                    buf.slice(*offset..*offset + *size),
                                );
                            } else {
                                valid_streams = false;
                                break;
                            }
                        }
                        VertexStreamSource::DefaultAttr => {
                            pass.set_vertex_buffer(
                                slot_i as u32,
                                self.gpu.default_vertex_buffer.slice(..),
                            );
                        }
                    }
                }
                if !valid_streams {
                    continue;
                }

                match &draw.index_stream {
                    IndexStreamSource::None { first, count } => {
                        if *count > 0 {
                            pass.draw(*first..*first + *count, 0..1);
                        }
                    }
                    IndexStreamSource::Staging {
                        offset,
                        size,
                        format,
                        count,
                    } => {
                        if *count > 0 {
                            if let Some((ibuf, _)) = &self.index_arena {
                                pass.set_index_buffer(
                                    ibuf.slice(*offset..*offset + *size),
                                    *format,
                                );
                                pass.draw_indexed(0..*count, 0, 0..1);
                            }
                        }
                    }
                }
            }
        }

        self.gpu.queue.submit(Some(encoder.finish()));
        self.uniform_staging.clear();
        self.vertex_staging.clear();
        self.index_staging.clear();
    }

    pub(crate) fn snapshot_top_down_rgba(&mut self) -> Arc<[u8]> {
        self.flush();
        let (w, h) = (self.width, self.height);
        if w == 0 || h == 0 {
            return Arc::from([]);
        }
        let Some(color_tex) = &self.color_texture else {
            return Arc::from(vec![0u8; (w as usize) * (h as usize) * 4]);
        };

        let unpadded_row = w * 4;
        let padded_row = align_up(
            unpadded_row as usize,
            wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize,
        ) as u32;
        let buf_size = (padded_row as u64) * (h as u64);

        let need_alloc = self
            .readback_buffer
            .as_ref()
            .map(|(_, bw, bh)| *bw != padded_row || *bh != h)
            .unwrap_or(true);
        if need_alloc {
            let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wd-readback"),
                size: buf_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            self.readback_buffer = Some((buf, padded_row, h));
        }

        let (readback_buf, _, _) = self.readback_buffer.as_ref().unwrap();
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: color_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.gpu.queue.submit(Some(encoder.finish()));

        let slice = readback_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.gpu.device.poll(wgpu::Maintain::Wait);
        let Ok(Ok(())) = rx.recv() else {
            return Arc::from(vec![0u8; (w as usize) * (h as usize) * 4]);
        };

        let mapped = slice.get_mapped_range();
        let row_bytes = unpadded_row as usize;
        let stride = padded_row as usize;
        let total_bytes = row_bytes * (h as usize);
        let mut out = vec![0u8; total_bytes];
        if stride == row_bytes {
            out.copy_from_slice(&mapped[..total_bytes]);
        } else {
            for y in 0..(h as usize) {
                let src = y * stride;
                let dst = y * row_bytes;
                out[dst..dst + row_bytes].copy_from_slice(&mapped[src..src + row_bytes]);
            }
        }
        drop(mapped);
        readback_buf.unmap();
        Arc::from(out)
    }

    fn alloc_tex_gen(&mut self) -> u64 {
        let gen = self.next_tex_gen;
        self.next_tex_gen = self.next_tex_gen.saturating_add(1);
        gen
    }

    fn ensure_sampler(&mut self, key: SamplerKey) {
        if self.samplers.contains_key(&key) {
            return;
        }
        let sampler = self.gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: gl_wrap_to_wgpu(key.wrap_s),
            address_mode_v: gl_wrap_to_wgpu(key.wrap_t),
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: gl_filter_to_wgpu(key.mag_filter),
            min_filter: gl_filter_to_wgpu(key.min_filter),
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        self.samplers.insert(key, sampler);
    }

    fn ensure_bind_group(&mut self, key: &BindGroupKey) {
        if self.bind_groups.contains_key(key) {
            return;
        }
        for &(_, skey) in &key.samplers {
            self.ensure_sampler(skey);
        }
        let Some((uniform_buf, _)) = &self.uniform_arena else {
            return;
        };
        let Some(prog) = self.programs.get(&key.program_id) else {
            return;
        };

        let mut entries = Vec::with_capacity(1 + prog.compiled.samplers.len() * 2);
        entries.push(wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: uniform_buf,
                offset: 0,
                size: NonZeroU64::new(prog.compiled.uniform_buffer_size as u64),
            }),
        });
        for (i, s) in prog.compiled.samplers.iter().enumerate() {
            let (gen, skey) = key.samplers.get(i).copied().unwrap_or((
                0,
                SamplerKey {
                    min_filter: GL_NEAREST,
                    mag_filter: GL_LINEAR,
                    wrap_s: GL_REPEAT,
                    wrap_t: GL_REPEAT,
                },
            ));
            let view = if gen == 0 {
                &self.gpu.default_texture_view
            } else {
                self.textures
                    .values()
                    .find(|t| t.generation == gen)
                    .and_then(|t| t.view.as_ref())
                    .unwrap_or(&self.gpu.default_texture_view)
            };
            let sampler = self
                .samplers
                .get(&skey)
                .unwrap_or(&self.gpu.default_sampler);
            entries.push(wgpu::BindGroupEntry {
                binding: s.texture_binding,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: s.sampler_binding,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }

        let bg = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &prog.bind_group_layout,
                entries: &entries,
            });
        self.bind_groups.insert(key.clone(), bg);
    }

    fn ensure_pipeline(&mut self, key: &PipelineKey) {
        let Some(prog) = self.programs.get_mut(&key.program_id) else {
            return;
        };
        if prog.pipelines.contains_key(key) {
            return;
        }
        let attr_storage: Vec<[wgpu::VertexAttribute; 1]> = key
            .attribs
            .iter()
            .map(|a| {
                [wgpu::VertexAttribute {
                    format: a.format,
                    offset: a.attrib_offset,
                    shader_location: a.location,
                }]
            })
            .collect();
        let buffer_layouts: Vec<wgpu::VertexBufferLayout<'_>> = key
            .attribs
            .iter()
            .zip(attr_storage.iter())
            .map(|(a, attrs)| wgpu::VertexBufferLayout {
                array_stride: a.stride,
                step_mode: if a.is_instance {
                    wgpu::VertexStepMode::Instance
                } else {
                    wgpu::VertexStepMode::Vertex
                },
                attributes: attrs,
            })
            .collect();

        let blend = key.blend_enabled.then(|| wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: gl_blend_to_wgpu(key.blend_src_rgb),
                dst_factor: gl_blend_to_wgpu(key.blend_dst_rgb),
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: gl_blend_to_wgpu(key.blend_src_alpha),
                dst_factor: gl_blend_to_wgpu(key.blend_dst_alpha),
                operation: wgpu::BlendOperation::Add,
            },
        });

        let pipeline = self
            .gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("wd-gles-pipe"),
                layout: Some(&prog.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &prog.vs_module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &buffer_layouts,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &prog.fs_module,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: key.topology,
                    strip_index_format: key.strip_index_format,
                    front_face: key.front_face,
                    cull_mode: key.cull_mode,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: key.depth_write,
                    depth_compare: key.depth_compare,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
        prog.pipelines.insert(key.clone(), pipeline);
    }
}

fn align_up(value: usize, align: usize) -> usize {
    if align <= 1 {
        return value;
    }
    (value + align - 1) / align * align
}

fn direct_vertex_format(slot: &VertexAttribState) -> Option<(wgpu::VertexFormat, u64, usize)> {
    let (fmt, elem_bytes) = match (slot.size, slot.data_type, slot.normalized) {
        (1, GL_FLOAT, _) => (wgpu::VertexFormat::Float32, 4usize),
        (2, GL_FLOAT, _) => (wgpu::VertexFormat::Float32x2, 8),
        (3, GL_FLOAT, _) => (wgpu::VertexFormat::Float32x3, 12),
        (4, GL_FLOAT, _) => (wgpu::VertexFormat::Float32x4, 16),
        (4, GL_UNSIGNED_BYTE, true) => (wgpu::VertexFormat::Unorm8x4, 4),
        (4, GL_BYTE, true) => (wgpu::VertexFormat::Snorm8x4, 4),
        (2, GL_UNSIGNED_SHORT, true) => (wgpu::VertexFormat::Unorm16x2, 4),
        (4, GL_UNSIGNED_SHORT, true) => (wgpu::VertexFormat::Unorm16x4, 8),
        (2, GL_SHORT, true) => (wgpu::VertexFormat::Snorm16x2, 4),
        (4, GL_SHORT, true) => (wgpu::VertexFormat::Snorm16x4, 8),
        _ => return None,
    };
    let stride = if slot.stride == 0 {
        elem_bytes
    } else {
        slot.stride
    };
    if stride == 0 || stride % 4 != 0 || stride < elem_bytes {
        return None;
    }
    Some((fmt, stride as u64, elem_bytes))
}

fn compute_wgpu_viewport(state: &RasterState, fb_w: u32, fb_h: u32) -> Option<[f32; 6]> {
    // cite: frameworks-base android_opengl_GLES20.cpp#glViewport, glDepthRangef
    let vx = state.viewport[0];
    let vy_gl = state.viewport[1];
    let vw = state.viewport[2];
    let vh = state.viewport[3];
    if vw <= 0 || vh <= 0 {
        return None;
    }
    let vy_top = (fb_h as i32) - (vy_gl + vh);
    let x = vx.clamp(0, fb_w as i32);
    let y = vy_top.clamp(0, fb_h as i32);
    let max_w = (fb_w as i32 - x).max(0);
    let max_h = (fb_h as i32 - y).max(0);
    let w = vw.min(max_w);
    let h = vh.min(max_h);
    if w <= 0 || h <= 0 {
        return None;
    }
    Some([
        x as f32,
        y as f32,
        w as f32,
        h as f32,
        state.depth_near.clamp(0.0, 1.0),
        state.depth_far.clamp(0.0, 1.0),
    ])
}

fn clamp_scissor_top_left(gl_scissor: [i32; 4], fb_w: u32, fb_h: u32) -> [u32; 4] {
    // cite: frameworks-base android_opengl_GLES20.cpp#glScissor
    let x0 = gl_scissor[0];
    let x1 = gl_scissor[0].saturating_add(gl_scissor[2]);
    let y_top0 = (fb_h as i32) - gl_scissor[1].saturating_add(gl_scissor[3]);
    let y_top1 = (fb_h as i32) - gl_scissor[1];
    let cx0 = x0.clamp(0, fb_w as i32);
    let cx1 = x1.clamp(0, fb_w as i32);
    let cy0 = y_top0.clamp(0, fb_h as i32);
    let cy1 = y_top1.clamp(0, fb_h as i32);
    let cw = (cx1 - cx0).max(0) as u32;
    let ch = (cy1 - cy0).max(0) as u32;
    [cx0 as u32, cy0 as u32, cw, ch]
}

fn gl_wrap_to_wgpu(mode: u32) -> wgpu::AddressMode {
    match mode {
        GL_CLAMP_TO_EDGE => wgpu::AddressMode::ClampToEdge,
        GL_MIRRORED_REPEAT => wgpu::AddressMode::MirrorRepeat,
        _ => wgpu::AddressMode::Repeat,
    }
}

fn gl_filter_to_wgpu(filter: u32) -> wgpu::FilterMode {
    match filter {
        GL_LINEAR | GL_LINEAR_MIPMAP_NEAREST | GL_LINEAR_MIPMAP_LINEAR => wgpu::FilterMode::Linear,
        _ => wgpu::FilterMode::Nearest,
    }
}

fn gl_compare_to_wgpu(func: u32) -> wgpu::CompareFunction {
    match func {
        GL_NEVER => wgpu::CompareFunction::Never,
        GL_LESS => wgpu::CompareFunction::Less,
        GL_EQUAL => wgpu::CompareFunction::Equal,
        GL_LEQUAL => wgpu::CompareFunction::LessEqual,
        GL_GREATER => wgpu::CompareFunction::Greater,
        GL_NOTEQUAL => wgpu::CompareFunction::NotEqual,
        GL_GEQUAL => wgpu::CompareFunction::GreaterEqual,
        GL_ALWAYS => wgpu::CompareFunction::Always,
        _ => wgpu::CompareFunction::Less,
    }
}

fn gl_alpha_func_to_mode(func: u32) -> f32 {
    match func {
        GL_NEVER => ALPHA_MODE_NEVER,
        GL_LESS => ALPHA_MODE_LESS,
        GL_EQUAL => ALPHA_MODE_EQUAL,
        GL_LEQUAL => ALPHA_MODE_LEQUAL,
        GL_GREATER => ALPHA_MODE_GREATER,
        GL_NOTEQUAL => ALPHA_MODE_NOTEQUAL,
        GL_GEQUAL => ALPHA_MODE_GEQUAL,
        GL_ALWAYS => ALPHA_MODE_ALWAYS,
        _ => ALPHA_MODE_ALWAYS,
    }
}

fn gl_blend_to_wgpu(factor: u32) -> wgpu::BlendFactor {
    match factor {
        GL_ZERO => wgpu::BlendFactor::Zero,
        GL_ONE => wgpu::BlendFactor::One,
        GL_SRC_COLOR => wgpu::BlendFactor::Src,
        GL_ONE_MINUS_SRC_COLOR => wgpu::BlendFactor::OneMinusSrc,
        GL_DST_COLOR => wgpu::BlendFactor::Dst,
        GL_ONE_MINUS_DST_COLOR => wgpu::BlendFactor::OneMinusDst,
        GL_SRC_ALPHA => wgpu::BlendFactor::SrcAlpha,
        GL_ONE_MINUS_SRC_ALPHA => wgpu::BlendFactor::OneMinusSrcAlpha,
        GL_DST_ALPHA => wgpu::BlendFactor::DstAlpha,
        GL_ONE_MINUS_DST_ALPHA => wgpu::BlendFactor::OneMinusDstAlpha,
        GL_SRC_ALPHA_SATURATE => wgpu::BlendFactor::SrcAlphaSaturated,
        _ => wgpu::BlendFactor::One,
    }
}
