// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! GPU resources and the draw sequence: background, constellation
//! figures, stars, then the overlay of grids and ground. Used both for the
//! window and for off-screen screenshots.

use crate::labels::{GlyphInstance, LabelSet};
use crate::scene::{FrameUniforms, Scene};
use bytemuck::{Pod, Zeroable};
use sky_catalog::SkyData;
use sky_core::color::bv_to_rgb;
use wgpu::util::DeviceExt;

const COMMON_WGSL: &str = include_str!("shaders/common.wgsl");

fn shader(device: &wgpu::Device, label: &str, body: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(format!("{COMMON_WGSL}\n{body}").into()),
    })
}

/// Per-star instance data. Mirrors `StarIn` in stars.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StarInstance {
    dir: [f32; 3],
    vmag: f32,
    vel: [f32; 3],
    /// Linear RGB as RGBA8, read as Unorm8x4.
    color: u32,
}

/// One constellation segment. Mirrors `SegmentIn` in figures.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SegmentInstance {
    a_dir: [f32; 3],
    a_vel: [f32; 3],
    b_dir: [f32; 3],
    b_vel: [f32; 3],
}

const FIGURE_PIECES: u32 = 12; // PIECES in figures.wgsl

/// Label pipeline and glyph buffer; absent when no font was found.
struct Labels {
    set: LabelSet,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    /// Rewritten every frame with the glyphs placed for that frame.
    glyphs: wgpu::Buffer,
    capacity: usize,
}

pub struct Renderer {
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    background: wgpu::RenderPipeline,
    overlay: wgpu::RenderPipeline,
    stars_pipeline: wgpu::RenderPipeline,
    figures_pipeline: wgpu::RenderPipeline,
    stars: wgpu::Buffer,
    star_count: u32,
    segments: wgpu::Buffer,
    segment_count: u32,
    labels: Option<Labels>,
    /// Why labels are off, if they are.
    pub labels_problem: Option<String>,
}

impl Renderer {
    /// `pixel_ratio` sets the size labels are rasterised at.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        data: &SkyData,
        pixel_ratio: f64,
    ) -> Self {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(size_of::<FrameUniforms>() as u64),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hipparchus"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let sky = shader(device, "sky.wgsl", include_str!("shaders/sky.wgsl"));
        let stars_sh = shader(device, "stars.wgsl", include_str!("shaders/stars.wgsl"));
        let figures_sh = shader(device, "figures.wgsl", include_str!("shaders/figures.wgsl"));

        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let make = |label: &str,
                    module: &wgpu::ShaderModule,
                    vs: &str,
                    fs: &str,
                    buffers: &[Option<wgpu::VertexBufferLayout>],
                    topology: wgpu::PrimitiveTopology,
                    blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let star_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Unorm8x4
        ];
        let segment_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3
        ];
        let tri_list = wgpu::PrimitiveTopology::TriangleList;

        let background = make("background", &sky, "vs_fullscreen", "fs_background", &[], tri_list, None);
        let overlay = make(
            "overlay",
            &sky,
            "vs_fullscreen",
            "fs_overlay",
            &[],
            tri_list,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let stars_pipeline = make(
            "stars",
            &stars_sh,
            "vs_star",
            "fs_star",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<StarInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &star_attrs,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(additive),
        );
        let figures_pipeline = make(
            "figures",
            &figures_sh,
            "vs_figure",
            "fs_figure",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<SegmentInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &segment_attrs,
            })],
            tri_list,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );

        let star_data: Vec<StarInstance> = data
            .catalog
            .stars
            .iter()
            .map(|s| {
                let rgb = bv_to_rgb(s.bv).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                StarInstance {
                    dir: s.dir,
                    vmag: s.vmag,
                    vel: s.vel,
                    color: u32::from_le_bytes([rgb[0], rgb[1], rgb[2], 255]),
                }
            })
            .collect();

        let index = data.hip_index();
        let segment_data: Vec<SegmentInstance> = data
            .figures
            .iter()
            .flat_map(|f| f.hips.windows(2))
            .filter_map(|pair| {
                let a = &data.catalog.stars[*index.get(&pair[0])?];
                let b = &data.catalog.stars[*index.get(&pair[1])?];
                Some(SegmentInstance { a_dir: a.dir, a_vel: a.vel, b_dir: b.dir, b_vel: b.vel })
            })
            .collect();

        let stars = buffer_with(device, "stars", &star_data);
        let segments = buffer_with(device, "constellation segments", &segment_data);

        let (labels, labels_problem) = match LabelSet::new(data, pixel_ratio) {
            Ok(set) => (Some(Self::create_labels(device, queue, format, &layout, set)), None),
            Err(e) => (None, Some(e)),
        };

        Self {
            uniforms,
            bind_group,
            background,
            overlay,
            stars_pipeline,
            figures_pipeline,
            stars,
            star_count: star_data.len() as u32,
            segments,
            segment_count: segment_data.len() as u32,
            labels,
            labels_problem,
        }
    }

    fn create_labels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        frame_layout: &wgpu::BindGroupLayout,
        set: LabelSet,
    ) -> Labels {
        let size = wgpu::Extent3d { width: set.atlas.width, height: set.atlas.height, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyph atlas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &set.atlas.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(set.atlas.width),
                rows_per_image: Some(set.atlas.height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Glyph quads sit on whole pixels, so nearest sampling is exact.
        let sampler =
            device.create_sampler(&wgpu::SamplerDescriptor { label: Some("glyph atlas"), ..Default::default() });
        let atlas_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glyph atlas"),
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
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glyph atlas"),
            layout: &atlas_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("labels"),
            bind_group_layouts: &[Some(frame_layout), Some(&atlas_layout)],
            immediate_size: 0,
        });
        let module = shader(device, "labels.wgsl", include_str!("shaders/labels.wgsl"));
        let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Unorm8x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("labels"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_glyph"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<GlyphInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_glyph"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let capacity = set.max_glyphs();
        let glyphs = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("label glyphs"),
            size: (capacity.max(1) * size_of::<GlyphInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Labels { set, pipeline, bind_group, glyphs, capacity }
    }

    /// Places this frame's labels. Empty when labels are unavailable.
    pub fn label_glyphs(&self, scene: &Scene, size: (u32, u32)) -> Vec<GlyphInstance> {
        self.labels.as_ref().map_or_else(Vec::new, |l| l.set.frame_glyphs(scene, size))
    }

    pub fn render(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        frame: &FrameUniforms,
        glyphs: &[GlyphInstance],
    ) {
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(frame));
        let glyph_count = match &self.labels {
            Some(l) if !glyphs.is_empty() => {
                let n = glyphs.len().min(l.capacity);
                queue.write_buffer(&l.glyphs, 0, bytemuck::cast_slice(&glyphs[..n]));
                n as u32
            }
            _ => 0,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);

        pass.set_pipeline(&self.background);
        pass.draw(0..3, 0..1);

        if self.segment_count > 0 {
            pass.set_pipeline(&self.figures_pipeline);
            pass.set_vertex_buffer(0, self.segments.slice(..));
            pass.draw(0..6 * FIGURE_PIECES, 0..self.segment_count);
        }

        pass.set_pipeline(&self.stars_pipeline);
        pass.set_vertex_buffer(0, self.stars.slice(..));
        pass.draw(0..4, 0..self.star_count);

        pass.set_pipeline(&self.overlay);
        pass.draw(0..3, 0..1);

        if let Some(labels) = &self.labels
            && glyph_count > 0
        {
            pass.set_pipeline(&labels.pipeline);
            pass.set_bind_group(1, &labels.bind_group, &[]);
            pass.set_vertex_buffer(0, labels.glyphs.slice(..));
            pass.draw(0..4, 0..glyph_count);
        }
    }
}

fn buffer_with<T: Pod>(device: &wgpu::Device, label: &str, items: &[T]) -> wgpu::Buffer {
    // A zero-sized vertex buffer is invalid; keep one dummy element.
    let bytes: Vec<u8> = if items.is_empty() { vec![0; size_of::<T>()] } else { bytemuck::cast_slice(items).to_vec() };
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: &bytes,
        usage: wgpu::BufferUsages::VERTEX,
    })
}

/// Picks an adapter, preferring a discrete GPU, and opens a device.
pub async fn open_device(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no usable graphics adapter: {e}"))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("hipparchus"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("could not open the graphics device: {e}"))?;
    Ok((adapter, device, queue))
}
