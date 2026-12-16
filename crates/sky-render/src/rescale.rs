// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The render scale, for modest graphics: the sky is drawn at a fraction
//! of the window's resolution, then stretched to fill it. A frame's cost
//! is mostly in its pixels, so 75% of the width and height costs a little
//! over half as much. The interface is drawn afterwards at full
//! resolution, so its text stays sharp.

const SHADER: &str = include_str!("shaders/rescale.wgsl");

/// The render scales allowed.
pub const RENDER_SCALES: std::ops::RangeInclusive<f32> = 0.5..=1.0;

/// The size the sky is drawn at for a window of `size` pixels at `scale`.
pub fn scaled_size(size: (u32, u32), scale: f32) -> (u32, u32) {
    let s = scale.clamp(*RENDER_SCALES.start(), *RENDER_SCALES.end());
    let side = |n: u32| ((n as f32 * s).round() as u32).clamp(1, n.max(1));
    (side(size.0), side(size.1))
}

/// The smaller texture the sky is drawn into and the pass that stretches it.
pub struct Rescale {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    drawn: Option<(wgpu::Texture, (u32, u32))>,
    format: wgpu::TextureFormat,
}

impl Rescale {
    /// Stretches into targets of `format`; draws the sky in it too.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rescale.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rescale"),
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
            label: Some("rescale"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rescale"),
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rescale"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { pipeline, layout, sampler, drawn: None, format }
    }

    /// The texture to draw the sky into this frame, `size` pixels (already
    /// scaled): made again when the size changes.
    pub fn target(&mut self, device: &wgpu::Device, size: (u32, u32)) -> &wgpu::Texture {
        let size = (size.0.max(1), size.1.max(1));
        if self.drawn.as_ref().is_none_or(|(_, made)| *made != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("scaled sky"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.drawn = Some((texture, size));
        }
        match &self.drawn {
            Some((texture, _)) => texture,
            None => unreachable!("made above"),
        }
    }

    /// Lets the texture go, while the sky is drawn at full resolution.
    pub fn release(&mut self) {
        self.drawn = None;
    }

    /// Stretches the sky drawn this frame over all of `target`.
    pub fn apply(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let Some((texture, _)) = &self.drawn else { return };
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rescale"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rescale"),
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
    fn scaled_sizes() {
        assert_eq!(scaled_size((1920, 1080), 0.75), (1440, 810));
        assert_eq!(scaled_size((1920, 1080), 1.0), (1920, 1080));
        assert_eq!(scaled_size((1920, 1080), 0.1), (960, 540), "no lower than half");
        assert_eq!(scaled_size((1920, 1080), 3.0), (1920, 1080), "never larger");
        assert_eq!(scaled_size((1, 1), 0.5), (1, 1));
    }
}
