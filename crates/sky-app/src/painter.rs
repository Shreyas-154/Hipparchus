// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws egui's output with wgpu, over the sky.
//!
//! egui's own wgpu painter follows an older wgpu, so the app draws egui's
//! triangles itself: one pipeline, one texture per egui texture, and a
//! scissor rectangle per mesh. egui's colours are premultiplied sRGB and
//! it expects blending in that space, so where the GPU allows a view of
//! the frame without the sRGB curve the interface is drawn into it as is;
//! elsewhere the shader converts each colour to linear light first.

use bytemuck::{Pod, Zeroable};
use sky_ui::egui;
use std::collections::HashMap;

const SHADER: &str = r#"
struct Screen {
    // logical size in points, 1 if the target applies the sRGB curve
    size: vec2<f32>,
    linear_target: u32,
    unused: u32,
};
@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) colour: vec4<f32>) -> Out {
    var out: Out;
    out.position = vec4<f32>(2.0 * pos.x / screen.size.x - 1.0, 1.0 - 2.0 * pos.y / screen.size.y, 0.0, 1.0);
    out.uv = uv;
    out.colour = colour;
    return out;
}

fn linear_from_gamma(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let c = in.colour * textureSample(image, image_sampler, in.uv);
    if screen.linear_target == 1u {
        return vec4<f32>(linear_from_gamma(c.rgb), c.a);
    }
    return c;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Screen {
    size: [f32; 2],
    linear_target: u32,
    unused: u32,
}

struct Texture {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

/// Where the interface is drawn: a view of the frame, its size in physical
/// pixels, and how many of them make a point.
#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub view: &'a wgpu::TextureView,
    pub size: (u32, u32),
    pub pixels_per_point: f32,
}

pub struct Painter {
    pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    screen_group: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    textures: HashMap<egui::TextureId, Texture>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The target applies the sRGB curve itself, so colours are converted.
    linear_target: bool,
}

/// The view format to draw the interface into: the frame's format without
/// the sRGB curve, if `allowed`; else the frame's own format.
pub fn ui_format(frame_format: wgpu::TextureFormat, allowed: bool) -> wgpu::TextureFormat {
    if allowed { frame_format.remove_srgb_suffix() } else { frame_format }
}

impl Painter {
    /// A painter drawing into views of `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("interface"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interface screen"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interface texture"),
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("interface"),
            bind_group_layouts: &[Some(&screen_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("interface"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<egui::epaint::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("interface screen"),
            size: size_of::<Screen>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let screen_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interface screen"),
            layout: &screen_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() }],
        });
        Self {
            pipeline,
            screen,
            screen_group,
            texture_layout,
            textures: HashMap::new(),
            vertices: vertex_buffer(device, "interface vertices", wgpu::BufferUsages::VERTEX, 1 << 16),
            indices: vertex_buffer(device, "interface indices", wgpu::BufferUsages::INDEX, 1 << 16),
            linear_target: format.has_srgb_suffix(),
        }
    }

    /// Creates and updates textures. Call before `paint`.
    pub fn update_textures(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, delta: &egui::TexturesDelta) {
        for (id, deltas) in &delta.set {
            for d in deltas {
                let egui::ImageData::Color(image) = &d.image;
                let [w, h] = image.resolution();
                if w == 0 || h == 0 {
                    continue;
                }
                let pixels: &[u8] = bytemuck::cast_slice(image.pixels());
                let origin = match d.pos {
                    Some([x, y]) => wgpu::Origin3d { x: x as u32, y: y as u32, z: 0 },
                    None => wgpu::Origin3d::ZERO,
                };
                if d.pos.is_none() {
                    self.textures.insert(*id, self.create_texture(device, (w as u32, h as u32), &d.options));
                }
                let Some(texture) = self.textures.get(id) else { continue };
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture.texture,
                        mip_level: 0,
                        origin,
                        aspect: wgpu::TextureAspect::All,
                    },
                    pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * w as u32),
                        rows_per_image: Some(h as u32),
                    },
                    wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
                );
            }
        }
    }

    /// Frees the textures egui no longer needs. Call after `paint`.
    pub fn free_textures(&mut self, delta: &egui::TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn create_texture(&self, device: &wgpu::Device, size: (u32, u32), options: &egui::TextureOptions) -> Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("interface image"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // egui's pixels are sRGB already; sampled as they are.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let filter = |f: egui::TextureFilter| match f {
            egui::TextureFilter::Nearest => wgpu::FilterMode::Nearest,
            egui::TextureFilter::Linear => wgpu::FilterMode::Linear,
        };
        let address = match options.wrap_mode {
            egui::TextureWrapMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
            egui::TextureWrapMode::Repeat => wgpu::AddressMode::Repeat,
            egui::TextureWrapMode::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("interface image"),
            address_mode_u: address,
            address_mode_v: address,
            mag_filter: filter(options.magnification),
            min_filter: filter(options.minification),
            ..Default::default()
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interface image"),
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        Texture { texture, bind_group }
    }

    /// Draws `primitives` over what `target` holds.
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        primitives: &[egui::ClippedPrimitive],
    ) {
        let Target { view, size, pixels_per_point } = *target;
        let meshes: Vec<(&egui::Rect, &egui::Mesh)> = primitives
            .iter()
            .filter_map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(mesh) if !mesh.indices.is_empty() => Some((&p.clip_rect, mesh)),
                _ => None,
            })
            .collect();
        let vertex_bytes: usize =
            meshes.iter().map(|(_, m)| m.vertices.len() * size_of::<egui::epaint::Vertex>()).sum();
        let index_bytes: usize = meshes.iter().map(|(_, m)| m.indices.len() * 4).sum();
        if self.vertices.size() < vertex_bytes as u64 {
            self.vertices = vertex_buffer(
                device,
                "interface vertices",
                wgpu::BufferUsages::VERTEX,
                vertex_bytes.next_power_of_two(),
            );
        }
        if self.indices.size() < index_bytes as u64 {
            self.indices =
                vertex_buffer(device, "interface indices", wgpu::BufferUsages::INDEX, index_bytes.next_power_of_two());
        }
        let mut vertex_data = Vec::with_capacity(vertex_bytes);
        let mut index_data = Vec::with_capacity(index_bytes);
        for (_, mesh) in &meshes {
            vertex_data.extend_from_slice(bytemuck::cast_slice(&mesh.vertices));
            index_data.extend_from_slice(bytemuck::cast_slice(&mesh.indices));
        }
        if !vertex_data.is_empty() {
            queue.write_buffer(&self.vertices, 0, &vertex_data);
            queue.write_buffer(&self.indices, 0, &index_data);
        }
        let points = [size.0 as f32 / pixels_per_point, size.1 as f32 / pixels_per_point];
        queue.write_buffer(
            &self.screen,
            0,
            bytemuck::bytes_of(&Screen { size: points, linear_target: u32::from(self.linear_target), unused: 0 }),
        );

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.screen_group, &[]);
        let (mut vertex_offset, mut index_offset) = (0u64, 0u64);
        for (clip, mesh) in meshes {
            let vertex_len = (mesh.vertices.len() * size_of::<egui::epaint::Vertex>()) as u64;
            let index_len = (mesh.indices.len() * 4) as u64;
            let scissor = scissor(clip, pixels_per_point, size);
            if let (Some((x, y, w, h)), Some(texture)) = (scissor, self.textures.get(&mesh.texture_id)) {
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(1, &texture.bind_group, &[]);
                pass.set_vertex_buffer(0, self.vertices.slice(vertex_offset..vertex_offset + vertex_len));
                pass.set_index_buffer(
                    self.indices.slice(index_offset..index_offset + index_len),
                    wgpu::IndexFormat::Uint32,
                );
                pass.draw_indexed(0..mesh.indices.len() as u32, 0, 0..1);
            }
            vertex_offset += vertex_len;
            index_offset += index_len;
        }
    }
}

fn vertex_buffer(device: &wgpu::Device, label: &str, usage: wgpu::BufferUsages, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        // Writes must be a multiple of four bytes long.
        size: (size.max(4).next_multiple_of(4)) as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A clip rectangle in points as a scissor in pixels, inside the target;
/// None if nothing of it is visible.
fn scissor(clip: &egui::Rect, pixels_per_point: f32, size: (u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let x0 = (clip.min.x * pixels_per_point).round().clamp(0.0, size.0 as f32) as u32;
    let y0 = (clip.min.y * pixels_per_point).round().clamp(0.0, size.1 as f32) as u32;
    let x1 = (clip.max.x * pixels_per_point).round().clamp(0.0, size.0 as f32) as u32;
    let y1 = (clip.max.y * pixels_per_point).round().clamp(0.0, size.1 as f32) as u32;
    (x1 > x0 && y1 > y0).then(|| (x0, y0, x1 - x0, y1 - y0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scissors_stay_inside_the_target() {
        let rect = |x0, y0, x1, y1| egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
        assert_eq!(scissor(&rect(10.0, 20.0, 110.0, 70.0), 1.5, (1920, 1080)), Some((15, 30, 150, 75)));
        assert_eq!(scissor(&rect(-50.0, -50.0, 5000.0, 5000.0), 1.0, (800, 600)), Some((0, 0, 800, 600)));
        assert_eq!(scissor(&rect(900.0, 10.0, 950.0, 20.0), 1.0, (800, 600)), None);
        assert_eq!(scissor(&egui::Rect::NOTHING, 1.0, (800, 600)), None);
    }

    #[test]
    fn vertices_are_what_the_pipeline_reads() {
        // pos (2 × f32), uv (2 × f32), colour (4 × u8)
        assert_eq!(size_of::<egui::epaint::Vertex>(), 20);
        assert_eq!(ui_format(wgpu::TextureFormat::Bgra8UnormSrgb, true), wgpu::TextureFormat::Bgra8Unorm);
        assert_eq!(ui_format(wgpu::TextureFormat::Bgra8UnormSrgb, false), wgpu::TextureFormat::Bgra8UnormSrgb);
    }
}
