// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Off-screen rendering to a PNG, without opening a window.

use crate::state::ViewState;
use anyhow::{Context, Result, anyhow};
use sky_catalog::SkyData;
use sky_render::{Renderer, build_uniforms, open_device};
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub fn screenshot(view: &ViewState, data: &SkyData, size: (u32, u32), out: &Path) -> Result<()> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (adapter, device, queue) = pollster::block_on(open_device(&instance, None)).map_err(|e| anyhow!(e))?;
    let info = adapter.get_info();
    eprintln!("rendering on {} ({:?})", info.name, info.backend);

    let renderer = Renderer::new(&device, &queue, FORMAT, data, 1.0);
    if let Some(problem) = &renderer.labels_problem {
        eprintln!("warning: {problem}");
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let target = texture.create_view(&wgpu::TextureViewDescriptor::default());

    let frame = view.sky_frame();
    let scene = view.scene(data, &frame);
    let uniforms = build_uniforms(&scene, size, 1.0);

    // Rows in a texture-to-buffer copy must be 256-byte aligned.
    let row_bytes = size.0 * 4;
    let padded_row = row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot readback"),
        size: padded_row as u64 * size.1 as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let glyphs = renderer.label_glyphs(&scene, size);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("screenshot") });
    renderer.render(&queue, &mut encoder, &target, &uniforms, &glyphs);
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(size.1),
            },
        },
        wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);

    readback.map_async(wgpu::MapMode::Read, .., |r| {
        if let Err(e) = r {
            eprintln!("screenshot readback failed: {e}");
        }
    });
    device.poll(wgpu::PollType::wait_indefinitely()).context("waiting for the GPU failed")?;

    let mapped = readback.get_mapped_range(..).map_err(|e| anyhow!("screenshot readback not mapped: {e:?}"))?;
    let mut pixels = Vec::with_capacity((row_bytes * size.1) as usize);
    for row in mapped.chunks(padded_row as usize) {
        pixels.extend_from_slice(&row[..row_bytes as usize]);
    }
    drop(mapped);
    readback.unmap();

    write_png(out, size, &pixels)
}

pub fn write_png(path: &Path, size: (u32, u32), rgba: &[u8]) -> Result<()> {
    let what = || format!("writing {}", path.display());
    let file = std::fs::File::create(path).with_context(what)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut w = enc.write_header().with_context(what)?;
    w.write_image_data(rgba).with_context(what)?;
    w.finish().with_context(what)
}
