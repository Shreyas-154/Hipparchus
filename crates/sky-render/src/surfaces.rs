// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The surfaces of the Moon and planets on the GPU: each body's map with
//! its mip levels (averaged in linear light, so a small disc keeps its
//! true brightness), and the radial profile of Saturn's rings. Bodies
//! without a map get a plain white one.

use sky_catalog::{SurfaceMap, SurfaceMaps};
use sky_core::Body;
use sky_ephem::physical::{RINGS_INNER_KM, RINGS_OUTER_KM, ring_at};
use std::collections::HashMap;

/// Texels across the ring profile: about 32 km each, so the Encke gap
/// (325 km) shows and the Keeler gap and F ring are averaged in.
pub const RING_TEXELS: usize = 2048;
/// Samples averaged into each ring texel.
const RING_SAMPLES: usize = 16;

/// One body's bind group (group 2 of the body pipeline): its map, the
/// ring profile and the sampler.
pub(crate) struct Surfaces {
    pub layout: wgpu::BindGroupLayout,
    groups: HashMap<Body, wgpu::BindGroup>,
    plain: wgpu::BindGroup,
    /// For each mapped body, 1 / the map's mean linear luminance, so the
    /// map shades the disc without changing its overall brightness.
    scales: HashMap<Body, f32>,
}

impl Surfaces {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, maps: &SurfaceMaps) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surface"),
            entries: &[
                texture_entry(0),
                texture_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("surface"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let rings = upload(
            device,
            queue,
            "ring profile",
            wgpu::TextureFormat::Rgba8Unorm,
            &[(RING_TEXELS as u32, 1, ring_profile())],
        );
        let group = |label: &str, map: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(map) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&rings) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            })
        };
        let white =
            upload(device, queue, "plain surface", wgpu::TextureFormat::Rgba8UnormSrgb, &[(1, 1, vec![255; 4])]);
        let plain = group("plain surface", &white);
        let mut groups = HashMap::new();
        let mut scales = HashMap::new();
        let limit = device.limits().max_texture_dimension_2d;
        let maps: Vec<_> = maps.iter().map(|(&body, map)| (body, map)).collect();
        let only: Vec<&SurfaceMap> = maps.iter().map(|(_, map)| *map).collect();
        each_mip_chain(&only, limit, |i, levels| {
            let body = maps[i].0;
            let Some((_, _, base)) = levels.first() else { return };
            let view = upload(device, queue, body.name(), wgpu::TextureFormat::Rgba8UnormSrgb, &levels);
            let mean = mean_luminance(levels[0].0, levels[0].1, base);
            scales.insert(body, (1.0 / mean.max(1e-3)) as f32);
            groups.insert(body, group(body.name(), &view));
        });
        Self { layout, groups, plain, scales }
    }

    /// The bind group for a disc: `body`'s map, or a plain one.
    pub fn group(&self, body: Option<Body>) -> &wgpu::BindGroup {
        body.and_then(|b| self.groups.get(&b)).unwrap_or(&self.plain)
    }

    /// 1 / the mean luminance of `body`'s map, or 0 without one.
    pub fn scale(&self, body: Body) -> f32 {
        self.scales.get(&body).copied().unwrap_or(0.0)
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// A texture with the given mip levels (width, height, RGBA8 bytes), and
/// its view.
pub(crate) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    format: wgpu::TextureFormat,
    levels: &[(u32, u32, Vec<u8>)],
) -> wgpu::TextureView {
    let (w, h) = (levels[0].0, levels[0].1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, (lw, lh, bytes)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: Some(*lh) },
            wgpu::Extent3d { width: *lw, height: *lh, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// The mip chains of `maps`, each handed to `take` with its index, in
/// order. They are worked out on all the processor's cores, a batch at a
/// time, so a modest computer starts quickly without holding every chain
/// in memory at once.
pub(crate) fn each_mip_chain(maps: &[&SurfaceMap], limit: u32, mut take: impl FnMut(usize, Vec<(u32, u32, Vec<u8>)>)) {
    let batch = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
    for (b, chunk) in maps.chunks(batch).enumerate() {
        let chains: Vec<_> = std::thread::scope(|s| {
            let running: Vec<_> = chunk.iter().map(|&map| s.spawn(move || mip_chain(map, limit))).collect();
            running.into_iter().map(|r| r.join().unwrap_or_default()).collect()
        });
        for (i, chain) in chains.into_iter().enumerate() {
            take(b * batch + i, chain);
        }
    }
}

/// A map and its mip levels down to 1 × 1, each level the average in linear
/// light of the four texels above it. A map wider than the GPU allows
/// starts at the first level that fits.
pub(crate) fn mip_chain(map: &SurfaceMap, limit: u32) -> Vec<(u32, u32, Vec<u8>)> {
    let lut: Vec<f32> = (0..=255u8).map(srgb_to_linear).collect();
    let mut levels = vec![(map.width, map.height, map.rgba.clone())];
    loop {
        let (w, h, ref bytes) = levels[levels.len() - 1];
        if w == 1 && h == 1 {
            break;
        }
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![255u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..3 {
                    let mut sum = 0.0;
                    let mut n = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                        sum += lut[usize::from(bytes[((sy * w + sx) * 4 + c) as usize])];
                        n += 1.0;
                    }
                    next[((y * nw + x) * 4 + c) as usize] = linear_to_srgb(sum / n);
                }
            }
        }
        levels.push((nw, nh, next));
    }
    let first = levels.iter().position(|(w, h, _)| *w <= limit && *h <= limit).unwrap_or(levels.len() - 1);
    levels.split_off(first)
}

/// The mean linear luminance of a map, each row weighted by the area of
/// sphere it covers.
pub(crate) fn mean_luminance(w: u32, h: u32, bytes: &[u8]) -> f64 {
    let lut: Vec<f64> = (0..=255u8).map(|c| f64::from(srgb_to_linear(c))).collect();
    let (mut sum, mut weight) = (0.0, 0.0);
    for y in 0..h {
        let lat = (0.5 - (f64::from(y) + 0.5) / f64::from(h)) * std::f64::consts::PI;
        let wy = lat.cos();
        let row = &bytes[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
        let luma: f64 = row
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                0.2126 * lut[usize::from(p[0])] + 0.7152 * lut[usize::from(p[1])] + 0.0722 * lut[usize::from(p[2])]
            })
            .sum();
        sum += wy * luma;
        weight += wy * f64::from(w);
    }
    sum / weight.max(1e-12)
}

/// Saturn's rings from RINGS_INNER_KM to RINGS_OUTER_KM: per texel, the
/// particles' albedo times their colour (linear, in red, green and blue)
/// and the fraction of light passing straight through (alpha), each the
/// average over the texel.
pub(crate) fn ring_profile() -> Vec<u8> {
    let span = RINGS_OUTER_KM - RINGS_INNER_KM;
    let mut out = Vec::with_capacity(RING_TEXELS * 4);
    for i in 0..RING_TEXELS {
        let (mut rgb, mut through, mut cover) = ([0.0; 3], 0.0, 0.0);
        for k in 0..RING_SAMPLES {
            let km = RINGS_INNER_KM + span * (i as f64 + (k as f64 + 0.5) / RING_SAMPLES as f64) / RING_TEXELS as f64;
            let (t, colour) = match ring_at(km) {
                Some(b) => ((-b.depth).exp(), b.colour.map(|c| c * b.albedo)),
                None => (1.0, [0.0; 3]),
            };
            through += t;
            // Colour weighted by how much the sample blocks.
            for c in 0..3 {
                rgb[c] += colour[c] * (1.0 - t);
            }
            cover += 1.0 - t;
        }
        let n = RING_SAMPLES as f64;
        let byte = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mean = |c: f64| if cover > 0.0 { c / cover } else { 0.0 };
        out.extend_from_slice(&[byte(mean(rgb[0])), byte(mean(rgb[1])), byte(mean(rgb[2])), byte(through / n)]);
    }
    // Clear at both ends, so nothing shows beyond the rings.
    out[..4].copy_from_slice(&[0, 0, 0, 255]);
    let n = out.len();
    out[n - 4..].copy_from_slice(&[0, 0, 0, 255]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_average_in_linear_light() {
        // Black and white checks average to linear grey (sRGB 188), not 128.
        let rgba: Vec<u8> = (0..16 * 8)
            .flat_map(|i| {
                let v = if (i % 16 + i / 16) % 2 == 0 { 255 } else { 0 };
                [v, v, v, 255]
            })
            .collect();
        let map = SurfaceMap { width: 16, height: 8, rgba };
        let levels = mip_chain(&map, 8192);
        assert_eq!(levels.len(), 5, "16x8, 8x4, 4x2, 2x1, 1x1");
        assert_eq!((levels[4].0, levels[4].1), (1, 1));
        assert!((i32::from(levels[1].2[0]) - 188).abs() <= 1, "{}", levels[1].2[0]);
        let capped = mip_chain(&map, 4);
        assert_eq!((capped[0].0, capped[0].1), (4, 2), "starts at the first level that fits");
        assert!((mean_luminance(16, 8, &map.rgba) - 0.5).abs() < 0.01);
    }

    /// The shader's ring span is the profile's, in Saturn's radii.
    #[test]
    fn the_shader_knows_the_ring_span() {
        let shader = include_str!("shaders/bodies.wgsl");
        let constant = |name: &str| -> f64 {
            let line = shader.lines().find(|l| l.starts_with(&format!("const {name}: f32 = "))).unwrap();
            line.split('=').nth(1).unwrap().trim().trim_end_matches(';').parse().unwrap()
        };
        let radius = sky_ephem::physical::equatorial_radius_km(Body::Saturn);
        assert!((constant("RING_INNER") - RINGS_INNER_KM / radius).abs() < 1e-6);
        assert!((constant("RING_OUTER") - RINGS_OUTER_KM / radius).abs() < 1e-6);
    }

    #[test]
    fn the_ring_profile_shows_the_rings_and_their_gaps() {
        let p = ring_profile();
        assert_eq!(p.len(), RING_TEXELS * 4);
        let at = |km: f64| {
            let i = ((km - RINGS_INNER_KM) / (RINGS_OUTER_KM - RINGS_INNER_KM) * RING_TEXELS as f64) as usize;
            &p[i * 4..i * 4 + 4]
        };
        assert!(at(105_000.0)[3] < 30, "the B ring is nearly opaque: {:?}", at(105_000.0));
        assert!(at(80_000.0)[3] > 200, "the C ring lets most light through");
        assert!(at(120_000.0)[3] > 220, "the Cassini Division is nearly clear");
        assert!(at(133_570.0)[3] > at(132_000.0)[3], "the Encke gap shows");
        assert_eq!(at(138_000.0)[3], 255, "nothing between the A and F rings");
        assert!(at(105_000.0)[0] > at(80_000.0)[0], "the B ring is brighter than the C ring");
    }
}
