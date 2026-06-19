use crate::{
    block::Block,
    camera::Camera,
    chunk::{BlockPos, CHUNK_HEIGHT, CHUNK_SIZE, ChunkPos},
    gpu_mesh::GpuMesh,
    mesh::{MeshData, Vertex},
    quality::QualitySettings,
};
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::{collections::HashMap, sync::Arc};
use winit::{dpi::PhysicalSize, window::Window};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_RESOLUTION: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    shadow_view_proj: [[f32; 4]; 4],
    camera_position: [f32; 4],
    sun_direction: [f32; 4],
    sun_color: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
    fog_color: [f32; 4],
    params: [f32; 4],
    torch_positions: [[f32; 4]; 8],
    torch_meta: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UiVertex {
    position: [f32; 2],
    color: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStats {
    pub drawn_chunks: usize,
    pub triangles: u64,
    pub gpu_mesh_bytes: usize,
}

pub struct Renderer {
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    size: PhysicalSize<u32>,
    scene_buffer: wgpu::Buffer,
    scene_bind_group: wgpu::BindGroup,
    shadow_bind_group: wgpu::BindGroup,
    sky_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    terrain_pipeline: wgpu::RenderPipeline,
    water_pipeline: wgpu::RenderPipeline,
    ui_pipeline: wgpu::RenderPipeline,
    depth: DepthTarget,
    shadow: DepthTarget,
    ui_vertex: wgpu::Buffer,
    ui_vertex_count: u32,
    chunks: HashMap<ChunkPos, GpuMesh>,
    adapter_name: String,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Result<Self> {
        let size = window.inner_size();
        let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(instance_descriptor);
        let surface = instance
            .create_surface(Arc::clone(&window))
            .context("create wgpu window surface")?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .context("find a graphics adapter")?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Fable Voxel device"),
                ..Default::default()
            })
            .await
            .context("create graphics device")?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .context("surface has no supported configuration")?;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);

        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let scene_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene uniform"),
            size: size_of::<SceneUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow = DepthTarget::new(&device, SHADOW_RESOLUTION, SHADOW_RESOLUTION, "shadow map");
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene bind group"),
            layout: &scene_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scene_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow scene layout"),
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
        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow scene bind group"),
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: scene_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene pipeline layout"),
            bind_group_layouts: &[Some(&scene_layout)],
            immediate_size: 0,
        });
        let empty_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui pipeline layout"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shadow pipeline layout"),
                bind_group_layouts: &[Some(&shadow_layout)],
                immediate_size: 0,
            });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/scene.wgsl").into()),
        });
        let ui_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/ui.wgsl").into()),
        });
        let vertex_layout = vertex_layout();
        let sky_pipeline = create_pipeline(
            &device,
            "sky pipeline",
            &pipeline_layout,
            &shader,
            "sky_vs",
            Some("sky_fs"),
            &[],
            config.format,
            None,
            None,
            false,
        );
        let shadow_pipeline = create_pipeline(
            &device,
            "shadow pipeline",
            &shadow_pipeline_layout,
            &shader,
            "shadow_vs",
            None,
            std::slice::from_ref(&vertex_layout),
            config.format,
            Some(DEPTH_FORMAT),
            None,
            true,
        );
        let terrain_pipeline = create_pipeline(
            &device,
            "terrain pipeline",
            &pipeline_layout,
            &shader,
            "terrain_vs",
            Some("terrain_fs"),
            std::slice::from_ref(&vertex_layout),
            config.format,
            Some(DEPTH_FORMAT),
            None,
            true,
        );
        let water_pipeline = create_pipeline(
            &device,
            "water pipeline",
            &pipeline_layout,
            &shader,
            "water_vs",
            Some("water_fs"),
            &[vertex_layout],
            config.format,
            Some(DEPTH_FORMAT),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );
        let ui_layout = wgpu::VertexBufferLayout {
            array_stride: size_of::<UiVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 8,
                    shader_location: 1,
                },
            ],
        };
        let ui_pipeline = create_pipeline(
            &device,
            "ui pipeline",
            &empty_layout,
            &ui_shader,
            "ui_vs",
            Some("ui_fs"),
            &[ui_layout],
            config.format,
            None,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );
        let ui_vertex = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crosshair vertices"),
            size: (size_of::<UiVertex>() * 256) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let depth = DepthTarget::new(&device, config.width, config.height, "main depth");

        Ok(Self {
            instance,
            window,
            surface,
            device,
            queue,
            config,
            size,
            scene_buffer,
            scene_bind_group,
            shadow_bind_group,
            sky_pipeline,
            shadow_pipeline,
            terrain_pipeline,
            water_pipeline,
            ui_pipeline,
            depth,
            shadow,
            ui_vertex,
            ui_vertex_count: 0,
            chunks: HashMap::new(),
            adapter_name,
        })
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.size = size;
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.depth = DepthTarget::new(&self.device, size.width, size.height, "main depth");
    }

    pub fn upload_chunk(&mut self, pos: ChunkPos, mesh: MeshData) {
        self.chunks
            .insert(pos, GpuMesh::upload(&self.device, pos, mesh));
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) {
        self.chunks.remove(&pos);
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn output_size(&self) -> PhysicalSize<u32> {
        self.size
    }

    pub fn render(
        &mut self,
        camera: &Camera,
        time: f32,
        quality: QualitySettings,
        torches: &[BlockPos],
        selected: usize,
    ) -> RenderStats {
        let sun_angle = time * std::f32::consts::TAU;
        let sun_direction = Vec3::new(
            sun_angle.cos(),
            sun_angle.sin(),
            (sun_angle * 0.37).sin() * 0.32,
        )
        .normalize();
        let daylight = smoothstep(-0.15, 0.22, sun_direction.y);
        let sunset = (1.0 - (sun_direction.y.abs() / 0.32).clamp(0.0, 1.0)) * daylight;
        let sun_color = Vec3::new(1.0, 0.84 - sunset * 0.22, 0.62 - sunset * 0.28);
        let sky_zenith = Vec3::new(0.035, 0.055, 0.12).lerp(Vec3::new(0.18, 0.48, 0.78), daylight);
        let sky_horizon = Vec3::new(0.11, 0.10, 0.18).lerp(
            Vec3::new(
                0.66 + sunset * 0.22,
                0.75 - sunset * 0.22,
                0.82 - sunset * 0.46,
            ),
            daylight,
        );
        let fog_color = sky_horizon.lerp(Vec3::new(0.56, 0.64, 0.68), 0.24);
        let shadow_view_proj =
            shadow_matrix(camera.position, sun_direction, quality.shadow_distance);
        let view_projection = camera.view_projection();
        let mut torch_positions = [[0.0_f32; 4]; 8];
        for (slot, position) in torch_positions.iter_mut().zip(torches.iter().take(8)) {
            *slot = [
                position.x as f32 + 0.5,
                position.y as f32 + 0.7,
                position.z as f32 + 0.5,
                1.0,
            ];
        }
        let uniform = SceneUniform {
            view_proj: view_projection.to_cols_array_2d(),
            inv_view_proj: view_projection.inverse().to_cols_array_2d(),
            shadow_view_proj: shadow_view_proj.to_cols_array_2d(),
            camera_position: camera.position.extend(1.0).to_array(),
            sun_direction: sun_direction.extend(daylight).to_array(),
            sun_color: sun_color.extend(1.0).to_array(),
            sky_zenith: sky_zenith.extend(1.0).to_array(),
            sky_horizon: sky_horizon.extend(1.0).to_array(),
            fog_color: fog_color.extend(1.0).to_array(),
            params: [
                time * 600.0,
                quality.foliage_motion,
                quality.cloud_density,
                quality.render_distance as f32 * CHUNK_SIZE as f32,
            ],
            torch_positions,
            torch_meta: [torches.len().min(8) as f32, 0.0, 0.0, 0.0],
        };
        self.queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(&uniform));
        let ui_vertices = build_ui_vertices(
            self.config.width as f32 / self.config.height as f32,
            selected,
        );
        self.queue
            .write_buffer(&self.ui_vertex, 0, bytemuck::cast_slice(&ui_vertices));
        self.ui_vertex_count = ui_vertices.len() as u32;

        let mut visible: Vec<(ChunkPos, &GpuMesh, f32)> = self
            .chunks
            .iter()
            .filter_map(|(&pos, mesh)| {
                let center = Vec3::new(
                    pos.x as f32 * CHUNK_SIZE as f32 + CHUNK_SIZE as f32 * 0.5,
                    CHUNK_HEIGHT as f32 * 0.5,
                    pos.z as f32 * CHUNK_SIZE as f32 + CHUNK_SIZE as f32 * 0.5,
                );
                let distance = center.distance_squared(camera.position);
                let max_distance = (quality.render_distance as f32 * CHUNK_SIZE as f32).powi(2);
                (distance <= max_distance && camera.sphere_visible(center, 68.0))
                    .then_some((pos, mesh, distance))
            })
            .collect();
        visible.sort_by(|a, b| a.2.total_cmp(&b.2));

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return RenderStats::default();
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                if let Ok(surface) = self.instance.create_surface(Arc::clone(&self.window)) {
                    self.surface = surface;
                    self.surface.configure(&self.device, &self.config);
                }
                return RenderStats::default();
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return RenderStats::default(),
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_bind_group, &[]);
            for (_, mesh, distance) in &visible {
                if *distance > quality.shadow_distance * quality.shadow_distance {
                    continue;
                }
                if let (Some(vertex), Some(index)) = (&mesh.opaque_vertex, &mesh.opaque_index) {
                    pass.set_vertex_buffer(0, vertex.slice(..));
                    pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.opaque_index_count, 0, 0..1);
                }
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sky pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(0, &self.scene_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.scene_bind_group, &[]);
            pass.set_pipeline(&self.terrain_pipeline);
            for (_, mesh, _) in &visible {
                if let (Some(vertex), Some(index)) = (&mesh.opaque_vertex, &mesh.opaque_index) {
                    pass.set_vertex_buffer(0, vertex.slice(..));
                    pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.opaque_index_count, 0, 0..1);
                }
            }
            pass.set_pipeline(&self.water_pipeline);
            for (_, mesh, _) in visible.iter().rev() {
                if let (Some(vertex), Some(index)) = (&mesh.water_vertex, &mesh.water_index) {
                    pass.set_vertex_buffer(0, vertex.slice(..));
                    pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.water_index_count, 0, 0..1);
                }
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.ui_pipeline);
            pass.set_vertex_buffer(0, self.ui_vertex.slice(..));
            pass.draw(0..self.ui_vertex_count, 0..1);
        }

        self.queue.submit(Some(encoder.finish()));
        frame.present();
        RenderStats {
            drawn_chunks: visible.len(),
            triangles: visible
                .iter()
                .map(|(_, mesh, _)| u64::from(mesh.triangle_count))
                .sum(),
            gpu_mesh_bytes: self.chunks.values().map(|mesh| mesh.bytes).sum(),
        }
    }
}

struct DepthTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl DepthTarget {
    fn new(device: &wgpu::Device, width: u32, height: u32, label: &str) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            _texture: texture,
            view,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn create_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex_entry: &str,
    fragment_entry: Option<&str>,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    color_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
    blend: Option<wgpu::BlendState>,
    depth_write: bool,
) -> wgpu::RenderPipeline {
    let targets = [Some(wgpu::ColorTargetState {
        format: color_format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: if fragment_entry.is_none() {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                }
            } else {
                Default::default()
            },
        }),
        multisample: Default::default(),
        fragment: fragment_entry.map(|entry_point| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Uint32,
        4 => Uint32
    ];
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

fn shadow_matrix(camera: Vec3, sun_direction: Vec3, distance: f32) -> Mat4 {
    let focus = camera + Vec3::new(0.0, -18.0, 0.0);
    let eye = focus + sun_direction * (distance + 80.0);
    let view = Mat4::look_at_rh(eye, focus, Vec3::Y);
    let projection = Mat4::orthographic_rh(
        -distance,
        distance,
        -distance,
        distance,
        1.0,
        distance * 3.0 + 120.0,
    );
    projection * view
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn build_ui_vertices(aspect: f32, selected: usize) -> Vec<UiVertex> {
    let mut vertices = Vec::with_capacity(160);
    let white = [0.96, 0.98, 1.0, 0.88];
    push_quad(&mut vertices, [-0.012, -0.0015], [0.012, 0.0015], white);
    push_quad(&mut vertices, [-0.0009, -0.019], [0.0009, 0.019], white);

    let slot_height = 0.075;
    let slot_width = slot_height / aspect.max(0.5);
    let gap = slot_width * 0.10;
    let total_width = slot_width * 8.0 + gap * 7.0;
    let start_x = -total_width * 0.5;
    let bottom = -0.94;
    for (index, block) in Block::PLACEABLE.iter().copied().enumerate() {
        let x0 = start_x + index as f32 * (slot_width + gap);
        let x1 = x0 + slot_width;
        let y0 = bottom;
        let y1 = bottom + slot_height;
        push_quad(
            &mut vertices,
            [x0, y0],
            [x1, y1],
            if index == selected {
                [0.92, 0.78, 0.28, 0.95]
            } else {
                [0.04, 0.055, 0.07, 0.78]
            },
        );
        let inset = 0.008;
        push_quad(
            &mut vertices,
            [x0 + inset / aspect, y0 + inset],
            [x1 - inset / aspect, y1 - inset],
            ui_block_color(block),
        );
    }
    vertices
}

fn push_quad(vertices: &mut Vec<UiVertex>, min: [f32; 2], max: [f32; 2], color: [f32; 4]) {
    for position in [
        [min[0], min[1]],
        [max[0], min[1]],
        [max[0], max[1]],
        [min[0], min[1]],
        [max[0], max[1]],
        [min[0], max[1]],
    ] {
        vertices.push(UiVertex { position, color });
    }
}

fn ui_block_color(block: Block) -> [f32; 4] {
    match block {
        Block::Stone => [0.42, 0.44, 0.47, 1.0],
        Block::Dirt => [0.42, 0.29, 0.18, 1.0],
        Block::Grass => [0.31, 0.58, 0.22, 1.0],
        Block::Sand => [0.78, 0.68, 0.43, 1.0],
        Block::Snow => [0.86, 0.91, 0.95, 1.0],
        Block::Wood => [0.40, 0.26, 0.12, 1.0],
        Block::Leaves => [0.20, 0.48, 0.19, 1.0],
        Block::Torch => [1.0, 0.54, 0.12, 1.0],
        _ => [0.8, 0.2, 0.8, 1.0],
    }
}
