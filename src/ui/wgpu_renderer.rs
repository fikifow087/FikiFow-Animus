use crate::preferensi::PenyaringTampilan;
use crate::ui::gl_renderer::{DataTeksturGlUpload, PerintahGambarLayerGl, VertexKanvasGl};
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use std::collections::HashMap;
use std::sync::Arc;

const SHADER_KANVAS_WGSL: &str = r#"
struct Uniforms {
    viewport_points: vec4<f32>,
};
@group(0) @binding(0)
var<uniform> u_uniforms: Uniforms;

@group(1) @binding(0)
var t_tekstur: texture_2d<f32>;
@group(1) @binding(1)
var s_tekstur: sampler;

struct VertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let ndc_x = ((in.pos.x - u_uniforms.viewport_points.x) / u_uniforms.viewport_points.z) * 2.0 - 1.0;
    let ndc_y = 1.0 - ((in.pos.y - u_uniforms.viewport_points.y) / u_uniforms.viewport_points.w) * 2.0;
    out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex = textureSample(t_tekstur, s_tekstur, in.uv);
    return vec4<f32>(tex.rgb * in.color.rgb, tex.a * in.color.a);
}
"#;

struct TeksturWgpu {
    _texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

struct DrawSliceWgpu {
    id_unik: String,
    index_start: u32,
    index_count: u32,
    base_vertex: i32,
}

/// Renderer kanvas khusus backend `wgpu` (DX12 & Vulkan 1.1/1.2) dengan straight-alpha blending
/// (`ALPHA_BLENDING`), sehingga opacity 1%-99% bebas dari bug white-solid `egui_wgpu`.
pub struct RendererKanvasWgpu {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    tekstur_bind_group_layout: wgpu::BindGroupLayout,
    sampler_nearest: wgpu::Sampler,
    sampler_linear: wgpu::Sampler,
    tekstur_map: HashMap<String, TeksturWgpu>,
    vertex_buffer: wgpu::Buffer,
    vertex_kapasitas: usize,
    index_buffer: wgpu::Buffer,
    index_kapasitas: usize,
    slices_frame: Vec<DrawSliceWgpu>,
    format_tekstur: wgpu::TextureFormat,
}

impl RendererKanvasWgpu {
    pub fn baru(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fikifow_kanvas_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER_KANVAS_WGSL.into()),
        });

        let uniform_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("kanvas_uniform_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let tekstur_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("kanvas_tekstur_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kanvas_pipeline_layout"),
            bind_group_layouts: &[&uniform_bind_group_layout, &tekstur_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kanvas_wgpu_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<VertexKanvasGl>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 8,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 16,
                            shader_location: 2,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kanvas_uniform_buf"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kanvas_uniform_bg"),
            layout: &uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let sampler_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kanvas_sampler_nearest"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kanvas_sampler_linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let vertex_kapasitas = 4096;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kanvas_vertex_buf"),
            size: (vertex_kapasitas * std::mem::size_of::<VertexKanvasGl>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let index_kapasitas = 16384;
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kanvas_index_buf"),
            size: (index_kapasitas * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let format_tekstur = if target_format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        Self {
            pipeline,
            uniform_buffer,
            uniform_bind_group,
            tekstur_bind_group_layout,
            sampler_nearest,
            sampler_linear,
            tekstur_map: HashMap::new(),
            vertex_buffer,
            vertex_kapasitas,
            index_buffer,
            index_kapasitas,
            slices_frame: Vec::new(),
            format_tekstur,
        }
    }

    pub fn pastikan_tekstur(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &DataTeksturGlUpload,
        penyaring: PenyaringTampilan,
    ) {
        if self.tekstur_map.contains_key(&data.id_unik) || data.lebar == 0 || data.tinggi == 0 {
            return;
        }
        let size = wgpu::Extent3d {
            width: data.lebar,
            height: data.tinggi,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&data.id_unik),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format_tekstur,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data.piksel_rgba,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * data.lebar),
                rows_per_image: Some(data.tinggi),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = match penyaring {
            PenyaringTampilan::Nearest => &self.sampler_nearest,
            PenyaringTampilan::Bilinear => &self.sampler_linear,
        };
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kanvas_tekstur_bg"),
            layout: &self.tekstur_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        self.tekstur_map.insert(
            data.id_unik.clone(),
            TeksturWgpu {
                _texture: texture,
                bind_group,
            },
        );
    }
}

/// Callback `egui_wgpu` untuk merender seluruh layer kanvas dalam satu batch.
pub struct CallbackKanvasWgpu {
    pub perlu_reset: bool,
    pub penyaring: PenyaringTampilan,
    pub pending_uploads: Arc<Vec<DataTeksturGlUpload>>,
    pub daftar_gambar: Arc<Vec<PerintahGambarLayerGl>>,
    pub viewport_points: [f32; 4],
}

impl CallbackTrait for CallbackKanvasWgpu {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(renderer) = callback_resources.get_mut::<RendererKanvasWgpu>() else {
            return Vec::new();
        };

        if self.perlu_reset {
            renderer.tekstur_map.clear();
        }
        for data in self.pending_uploads.iter() {
            renderer.pastikan_tekstur(device, queue, data, self.penyaring);
        }

        let u_bytes: &[u8] = unsafe {
            std::slice::from_raw_parts(
                self.viewport_points.as_ptr() as *const u8,
                std::mem::size_of::<[f32; 4]>(),
            )
        };
        queue.write_buffer(&renderer.uniform_buffer, 0, u_bytes);

        let mut all_vertices: Vec<VertexKanvasGl> = Vec::new();
        let mut all_indices: Vec<u32> = Vec::new();
        renderer.slices_frame.clear();

        for cmd in self.daftar_gambar.iter() {
            if cmd.vertices.is_empty()
                || cmd.indices.is_empty()
                || !renderer.tekstur_map.contains_key(&cmd.id_unik)
            {
                continue;
            }
            let base_vertex = all_vertices.len() as i32;
            let index_start = all_indices.len() as u32;
            let index_count = cmd.indices.len() as u32;
            all_vertices.extend_from_slice(&cmd.vertices);
            all_indices.extend_from_slice(&cmd.indices);
            renderer.slices_frame.push(DrawSliceWgpu {
                id_unik: cmd.id_unik.clone(),
                index_start,
                index_count,
                base_vertex,
            });
        }

        if all_vertices.len() > renderer.vertex_kapasitas {
            renderer.vertex_kapasitas = all_vertices.len().next_power_of_two();
            renderer.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kanvas_vertex_buf"),
                size: (renderer.vertex_kapasitas * std::mem::size_of::<VertexKanvasGl>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if all_indices.len() > renderer.index_kapasitas {
            renderer.index_kapasitas = all_indices.len().next_power_of_two();
            renderer.index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kanvas_index_buf"),
                size: (renderer.index_kapasitas * std::mem::size_of::<u32>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }

        if !all_vertices.is_empty() {
            let v_bytes: &[u8] = unsafe {
                std::slice::from_raw_parts(
                    all_vertices.as_ptr() as *const u8,
                    std::mem::size_of_val(all_vertices.as_slice()),
                )
            };
            queue.write_buffer(&renderer.vertex_buffer, 0, v_bytes);
        }
        if !all_indices.is_empty() {
            let i_bytes: &[u8] = unsafe {
                std::slice::from_raw_parts(
                    all_indices.as_ptr() as *const u8,
                    std::mem::size_of_val(all_indices.as_slice()),
                )
            };
            queue.write_buffer(&renderer.index_buffer, 0, i_bytes);
        }

        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        let Some(renderer) = callback_resources.get::<RendererKanvasWgpu>() else {
            return;
        };
        if renderer.slices_frame.is_empty() {
            return;
        }

        render_pass.set_pipeline(&renderer.pipeline);
        render_pass.set_bind_group(0, &renderer.uniform_bind_group, &[]);
        render_pass.set_vertex_buffer(0, renderer.vertex_buffer.slice(..));
        render_pass.set_index_buffer(renderer.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        for slice in &renderer.slices_frame {
            let Some(tex) = renderer.tekstur_map.get(&slice.id_unik) else {
                continue;
            };
            render_pass.set_bind_group(1, &tex.bind_group, &[]);
            render_pass.draw_indexed(
                slice.index_start..(slice.index_start + slice.index_count),
                slice.base_vertex,
                0..1,
            );
        }
    }
}
