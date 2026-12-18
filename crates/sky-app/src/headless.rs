// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Off-screen rendering to a PNG, without opening a window.

use crate::interface::{Interface, Shown};
use crate::painter::{Painter, Target, ui_format};
use crate::state::{Sky, ViewState, nameplate, search_rows, site};
use anyhow::{Context, Result, anyhow};
use sky_render::{GpuChoice, NightFilter, Renderer, Rescale, open_device, scaled_size};
use sky_ui::egui;
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Renders one frame to a PNG at `out`: the sky, and the interface over it
/// if `ui` is given; in red if `red` gives red night mode's brightness. The
/// profile's name, if set, is written as the image's author.
pub fn screenshot(
    view: &ViewState,
    sky: &Sky,
    size: (u32, u32),
    out: &Path,
    ui: Option<&mut Interface>,
    red: Option<f32>,
    gpu: GpuChoice,
) -> Result<()> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (adapter, device, queue) = pollster::block_on(open_device(&instance, None, gpu)).map_err(|e| anyhow!(e))?;
    let info = adapter.get_info();
    eprintln!("rendering on {} ({:?})", info.name, info.backend);
    let view_formats = adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::VIEW_FORMATS);
    let ui_target = ui_format(FORMAT, view_formats);
    let extra_views = [ui_target];

    let renderer = Renderer::new(
        &device,
        &queue,
        FORMAT,
        &sky.data,
        sky_render::Imagery { maps: Some(&sky.maps), milky_way: sky.milky_way.as_ref(), photos: &sky.photos },
        1.0,
        sky_ui::fonts::ARCHIVO_80,
    );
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
        view_formats: if ui_target == FORMAT { &[] } else { &extra_views },
        texture_binding_view_dimension: None,
    });
    // In red night mode the frame is drawn into a texture of its own, then
    // mapped to red into the one read back.
    let mut night = red.map(|_| NightFilter::new(&device, FORMAT, &[ui_target]));
    let drawn = match &mut night {
        Some(night) => night.frame(&device, size),
        None => &texture,
    };
    let target = drawn.create_view(&wgpu::TextureViewDescriptor::default());

    let frame = view.sky_frame(sky);
    let bodies = view.bodies(sky, &frame);
    let moons = crate::state::moon_views(sky, &frame, &bodies);
    let scene = view.scene(sky, &frame, &bodies, &moons);
    // Screenshots are drawn at full resolution, unless a quality is set
    // for the run with --quality (to see what it looks like).
    let render_scale = view.settings.interface.quality.render_scale().unwrap_or(1.0);
    let sky_size = scaled_size(size, render_scale);
    let list = renderer.prepare_scaled(&scene, size, 1.0, sky_size);
    let mut rescale = Rescale::new(&device, FORMAT);

    // Rows in a texture-to-buffer copy must be 256-byte aligned.
    let row_bytes = size.0 * 4;
    let padded_row = row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot readback"),
        size: padded_row as u64 * size.1 as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("screenshot") });
    if sky_size == size {
        renderer.render(&queue, &mut encoder, &target, &list);
    } else {
        let small = rescale.target(&device, sky_size).create_view(&wgpu::TextureViewDescriptor::default());
        renderer.render(&queue, &mut encoder, &small, &list);
        rescale.apply(&device, &mut encoder, &target);
        renderer.render_labels(&queue, &mut encoder, &target, &list);
    }
    if let Some(interface) = ui {
        let site = site(view, sky, &frame, &bodies);
        let mut plate = nameplate(view, sky, &frame, &bodies);
        let mut planner = crate::tonight::Planner::default();
        if let (Some(plate), Some(selected)) = (&mut plate, view.selected) {
            plate.readouts.extend(planner.readouts(view, sky, crate::state::found_of(selected)));
        }
        let timeline = view
            .settings
            .interface
            .timeline
            .then(|| planner.timeline(view, sky, view.selected.map(crate::state::found_of)))
            .flatten();
        let tonight = if interface.tonight.open { planner.tonight(view, sky) } else { None };
        let time = view.settings.interface.time_bar.then(|| crate::state::time_bar(view, &frame));
        let shown = Shown {
            site: &site,
            nameplate: plate.as_ref(),
            tonight,
            timeline: timeline.as_ref(),
            time: time.as_ref(),
            frame_times: None,
            graphics: sky_ui::setup::Graphics::Unknown,
        };
        let mut find = |query: &str| search_rows(sky, &frame, &bodies, query).1;
        if interface.panel.open {
            // A screenshot is one frame: the place list must be read first.
            let _ = sky.places.wait();
        }
        let formats = *view.formats();
        let mut find_place = |query: &str| crate::places::search(&sky.places, query, &formats).0;
        let mut settings = view.settings.clone();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0 as f32, size.1 as f32))),
            ..Default::default()
        };
        // The first frame lays out and loads fonts; the second is drawn.
        let mut painter = Painter::new(&device, ui_target);
        let (mut first, _) = interface.run(input(), &mut settings, &shown, &mut find, &mut find_place);
        painter.update_textures(&device, &queue, &first.textures_delta);
        first.textures_delta.clear();
        let (mut output, _) = interface.run(input(), &mut settings, &shown, &mut find, &mut find_place);
        painter.update_textures(&device, &queue, &output.textures_delta);
        output.textures_delta.clear();
        let ppp = output.pixels_per_point;
        let primitives = interface.ctx.tessellate(output.shapes, ppp);
        let ui_view = drawn.create_view(&wgpu::TextureViewDescriptor { format: Some(ui_target), ..Default::default() });
        let target = Target { view: &ui_view, size, pixels_per_point: ppp };
        painter.paint(&device, &queue, &mut encoder, &target, &primitives);
    }
    if let (Some(night), Some(brightness)) = (&night, red) {
        let screen = texture.create_view(&wgpu::TextureViewDescriptor::default());
        night.apply(&device, &queue, &mut encoder, &screen, brightness);
    }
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

    let author = view.settings.profile.you.name.trim();
    write_png(out, size, &pixels, (!author.is_empty()).then_some(author))
}

pub fn write_png(path: &Path, size: (u32, u32), rgba: &[u8], author: Option<&str>) -> Result<()> {
    let what = || format!("writing {}", path.display());
    let file = std::fs::File::create(path).with_context(what)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    enc.add_itxt_chunk("Software".into(), "Hipparchus".into()).with_context(what)?;
    if let Some(author) = author {
        enc.add_itxt_chunk("Author".into(), author.into()).with_context(what)?;
    }
    let mut w = enc.write_header().with_context(what)?;
    w.write_image_data(rgba).with_context(what)?;
    w.finish().with_context(what)
}
