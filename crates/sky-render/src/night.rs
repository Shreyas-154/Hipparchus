// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Red night mode (DESIGN.md section 6). Red light leaves the eye's dark
//! adaptation mostly intact, so at the telescope the whole screen is shown
//! in red: the sky, the interface, photographs and the logo alike. The
//! frame is drawn as usual into a texture of its own, then this pass maps
//! every pixel to red by its luminance as it goes to the screen. Nothing
//! can slip through in its own colours, whatever the theme.

use wgpu::util::DeviceExt;

const SHADER: &str = include_str!("shaders/night.wgsl");

/// The red brightness M allowed (a fraction of full red).
pub const RED_BRIGHTNESS: std::ops::RangeInclusive<f32> = 0.1..=1.0;

/// The red shown for a colour in linear light, as a value written to the
/// screen (0 to 1, gamma encoded): what the shader computes.
pub fn red_for(linear_rgb: [f32; 3], brightness: f32) -> f32 {
    let [r, g, b] = linear_rgb;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    y.clamp(0.0, 1.0).powf(1.0 / 2.2) * brightness.clamp(*RED_BRIGHTNESS.start(), *RED_BRIGHTNESS.end())
}

/// The red night pass and the texture the frame is drawn into first.
pub struct NightFilter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    /// The frame texture, its size and the formats it is viewed in.
    frame: Option<(wgpu::Texture, (u32, u32))>,
    format: wgpu::TextureFormat,
    view_formats: Vec<wgpu::TextureFormat>,
}

impl NightFilter {
    /// A filter writing to targets of `format` (an sRGB format, as the
    /// sky is drawn), whose frame texture may also be viewed as each of
    /// `view_formats` (the interface's view).
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, view_formats: &[wgpu::TextureFormat]) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("night.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("night"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("night"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("night"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("night"),
            contents: bytemuck::cast_slice(&[0.6f32, 0.0, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        Self {
            pipeline,
            layout,
            uniform,
            frame: None,
            format,
            view_formats: view_formats.iter().copied().filter(|&f| f != format).collect(),
        }
    }

    /// The texture to draw this frame into, `size` pixels: made again
    /// when the size changes.
    pub fn frame(&mut self, device: &wgpu::Device, size: (u32, u32)) -> &wgpu::Texture {
        let size = (size.0.max(1), size.1.max(1));
        if self.frame.as_ref().is_none_or(|(_, made)| *made != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("night frame"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &self.view_formats,
                texture_binding_view_dimension: None,
            });
            self.frame = Some((texture, size));
        }
        match &self.frame {
            Some((texture, _)) => texture,
            None => unreachable!("made above"),
        }
    }

    /// Lets the frame texture go, while red night mode is off.
    pub fn release(&mut self) {
        self.frame = None;
    }

    /// Draws the frame texture into `target` in red, at `brightness`
    /// (M, a fraction of full red). Call `frame` first.
    pub fn apply(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        brightness: f32,
    ) {
        let Some((texture, _)) = &self.frame else { return };
        let m = brightness.clamp(*RED_BRIGHTNESS.start(), *RED_BRIGHTNESS.end());
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&[m, 0.0, 0.0, 0.0]));
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("night"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("night"),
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_become_red_by_their_luminance() {
        // White at full brightness is the brightest red allowed.
        assert!((red_for([1.0, 1.0, 1.0], 0.6) - 0.6).abs() < 1e-6);
        assert_eq!(red_for([0.0, 0.0, 0.0], 0.6), 0.0);
        // Green looks brighter than blue, and stays so in red.
        assert!(red_for([0.0, 0.5, 0.0], 0.6) > red_for([0.0, 0.0, 0.5], 0.6));
        // Mid grey (0.18 linear) shows about half as bright as white.
        let grey = red_for([0.18, 0.18, 0.18], 1.0);
        assert!((grey - 0.459).abs() < 0.002, "{grey}");
        // Over-bright light is clipped, and M is kept in its range.
        assert_eq!(red_for([4.0, 4.0, 4.0], 1.0), 1.0);
        assert!((red_for([1.0, 1.0, 1.0], 5.0) - 1.0).abs() < 1e-6);
        assert!((red_for([1.0, 1.0, 1.0], 0.0) - 0.1).abs() < 1e-6);
    }
}
