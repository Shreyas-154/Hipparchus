// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! `--bench`: draws the sky many times without a window and reports how
//! long a frame takes, to measure Hipparchus on a given graphics adapter.
//! Each frame does what the window does every frame (the observer's frame,
//! the planets, the scene, the draw). Two figures come out: how many frames
//! a second it keeps up when frames follow one another as in the window
//! (the GPU is never left idle), and how long one frame takes from start
//! to finish when the GPU waits for each (latency).

use crate::state::{Sky, ViewState};
use anyhow::{Context, Result, anyhow};
use sky_render::{GpuChoice, Renderer, Rescale, open_device, scaled_size};
use std::time::{Duration, Instant};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Frames drawn first and not counted: shaders compile and caches fill.
const WARM_UP: usize = 5;

/// What a run measured.
#[derive(Debug)]
pub struct Timing {
    pub adapter: String,
    /// The quality drawn at: "Automatic: Medium, 80%".
    pub quality: String,
    pub frames: usize,
    /// Frames drawn one after another: the time per frame they averaged.
    pub throughput: Duration,
    /// One frame at a time, the GPU finishing each before the next.
    pub median: Duration,
    /// The slowest frame of each twenty, one at a time.
    pub p95: Duration,
}

impl Timing {
    pub fn report(&self, size: (u32, u32)) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        format!(
            "{} at {}x{}, quality {}: {:.2} ms a frame ({:.0} fps) over {} frames; one at a time, median {:.2} ms, 95th percentile {:.2} ms",
            self.adapter,
            size.0,
            size.1,
            self.quality,
            ms(self.throughput),
            1000.0 / ms(self.throughput).max(1e-6),
            self.frames,
            ms(self.median),
            ms(self.p95)
        )
    }
}

/// Draws `frames` frames of `view` at `size` pixels on the adapter `gpu`
/// asks for.
pub fn run(view: &ViewState, sky: &Sky, size: (u32, u32), frames: usize, gpu: GpuChoice) -> Result<Timing> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (adapter, device, queue) = pollster::block_on(open_device(&instance, None, gpu)).map_err(|e| anyhow!(e))?;
    let info = adapter.get_info();
    let renderer = Renderer::new(
        &device,
        &queue,
        FORMAT,
        &sky.data,
        sky_render::Imagery { maps: Some(&sky.maps), milky_way: sky.milky_way.as_ref(), photos: &sky.photos },
        1.0,
        sky_ui::fonts::ARCHIVO_80,
    );
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let target = texture.create_view(&wgpu::TextureViewDescriptor::default());
    // The quality, as the window would choose it on these graphics.
    let quality = view.settings.interface.quality;
    let sky_size = scaled_size(size, crate::quality::render_scale(quality, info.device_type));
    let mut rescale = Rescale::new(&device, FORMAT);
    let small = (sky_size != size)
        .then(|| rescale.target(&device, sky_size).create_view(&wgpu::TextureViewDescriptor::default()));
    let draw = || {
        let frame = view.sky_frame(sky);
        let bodies = view.bodies(sky, &frame);
        let moons = crate::state::moon_views(sky, &frame, &bodies);
        let list = renderer.prepare_scaled(&view.scene(sky, &frame, &bodies, &moons), size, 1.0, sky_size);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("bench") });
        match &small {
            Some(small) => {
                renderer.render(&queue, &mut encoder, small, &list);
                rescale.apply(&device, &mut encoder, &target);
                renderer.render_labels(&queue, &mut encoder, &target, &list);
            }
            None => renderer.render(&queue, &mut encoder, &target, &list),
        }
        queue.submit([encoder.finish()]);
    };
    let wait = || device.poll(wgpu::PollType::wait_indefinitely()).context("waiting for the GPU failed");
    let frames = frames.max(1);
    for _ in 0..WARM_UP {
        draw();
    }
    wait()?;
    // As the window draws: one frame after another, the GPU never idle.
    let started = Instant::now();
    for _ in 0..frames {
        draw();
    }
    wait()?;
    let throughput = started.elapsed() / frames as u32;
    // One at a time, for the latency.
    let mut times = Vec::with_capacity(frames);
    for _ in 0..frames {
        let started = Instant::now();
        draw();
        wait()?;
        times.push(started.elapsed());
    }
    let mut sorted = times.clone();
    sorted.sort();
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    Ok(Timing {
        adapter: format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type),
        quality: crate::quality::describe(quality, info.device_type),
        frames: times.len(),
        throughput,
        median: at(0.5),
        p95: at(0.95),
    })
}
