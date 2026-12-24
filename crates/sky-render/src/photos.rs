// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Photographs of galaxies, clusters and nebulae on the GPU: one texture
//! per photo (with mip levels averaged in linear light), and each frame
//! the photos in view, with the brightness to draw them at. photos.wgsl
//! draws them.

use crate::camera::Projector;
use crate::scene::{Scene, photo_scale};
use crate::surfaces::{each_mip_chain, upload};
use bytemuck::{Pod, Zeroable};
use sky_catalog::{Photo, SurfaceMap};
use sky_core::Vec3;

/// Cells along each side of a photo's grid. Mirrors GRID in photos.wgsl.
pub(crate) const GRID: u32 = 24;
/// Vertices drawn per photo: two triangles per cell.
pub(crate) const VERTICES: u32 = GRID * GRID * 6;

/// A photo fades in as its object grows on screen: from nothing at this
/// semi-major axis (logical pixels)...
const FADE_FROM_PX: f64 = 4.0;
/// ...to all of its light here.
const FADE_TO_PX: f64 = 16.0;
/// Its edges fade out over this share of its shorter side.
const FEATHER: f64 = 0.06;

/// One photo's place and brightness. Mirrors `PhotoIn` in photos.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct PhotoInstance {
    /// The tangent point (ICRS), and the luminance (cd/m²) for a linear
    /// value of 1, faded.
    centre: [f32; 4],
    /// East at the tangent point, and the feather in pixels.
    east: [f32; 4],
    /// North at the tangent point, and the power each pixel's linear
    /// luminance is taken to.
    north: [f32; 4],
    /// Radians per pixel: m00, m01, m10, m11.
    matrix: [f32; 4],
    /// The tangent point's pixel, width and height.
    pixel: [f32; 4],
}

/// What the CPU keeps of each photo to decide, each frame, whether and how
/// brightly to draw it.
struct Placed {
    instance: PhotoInstance,
    /// Luminance, cd/m², for a linear value of 1 at full strength.
    scale: f64,
    /// The middle of the photo (ICRS) and the angle to its farthest corner.
    middle: Vec3,
    radius: f64,
    /// The object's semi-major axis, radians.
    semi_major: f64,
}

pub(crate) struct Photos {
    pub layout: wgpu::BindGroupLayout,
    groups: Vec<wgpu::BindGroup>,
    placed: Vec<Placed>,
    /// Rewritten each frame with the photos drawn.
    pub instances: wgpu::Buffer,
}

impl Photos {
    /// `semi_major` gives each photo's object's semi-major axis, radians.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        photos: &[Photo],
        semi_major: impl Fn(&Photo) -> Option<f64>,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("photo"),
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("photo"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let limit = device.limits().max_texture_dimension_2d;
        let (mut groups, mut placed) = (Vec::new(), Vec::new());
        let maps: Vec<&SurfaceMap> = photos.iter().map(|p| &p.map).collect();
        // A photo too large for the GPU starts at a smaller level; the
        // shader works in the photo's own pixels whatever the level.
        each_mip_chain(&maps, limit, |i, levels| {
            let photo = &photos[i];
            if levels.is_empty() {
                return;
            }
            let view = upload(device, queue, &photo.image, wgpu::TextureFormat::Rgba8UnormSrgb, &levels);
            groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&photo.image),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            }));
            let (east, north) = photo.axes();
            let m = photo.matrix;
            let (pw, ph) = (f64::from(photo.map.width), f64::from(photo.map.height));
            let f = |x: f64| x as f32;
            let radius = photo.radius();
            placed.push(Placed {
                instance: PhotoInstance {
                    centre: [f(photo.centre.x), f(photo.centre.y), f(photo.centre.z), 0.0],
                    east: [f(east.x), f(east.y), f(east.z), f(FEATHER * pw.min(ph))],
                    north: [f(north.x), f(north.y), f(north.z), f(photo.stretch)],
                    matrix: [f(m[0][0]), f(m[0][1]), f(m[1][0]), f(m[1][1])],
                    pixel: [f(photo.pixel[0]), f(photo.pixel[1]), f(pw), f(ph)],
                },
                scale: photo_scale(photo.surface, photo.mean),
                middle: photo.middle(),
                radius,
                semi_major: semi_major(photo).filter(|a| *a > 0.0).unwrap_or(radius / 2.0),
            });
        });
        // A buffer may not be empty: one unused photo stands in.
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("photos"),
            size: (placed.len().max(1) * size_of::<PhotoInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { layout, groups, placed, instances }
    }

    pub fn group(&self, index: usize) -> &wgpu::BindGroup {
        &self.groups[index]
    }

    /// The photos this frame draws, as (photo, instance): those on screen
    /// whose objects are large enough there, faded in as they grow.
    pub fn visible(&self, scene: &Scene, size: (u32, u32), pixel_ratio: f64) -> Vec<(usize, PhotoInstance)> {
        if !scene.toggles.photos || self.placed.is_empty() {
            return Vec::new();
        }
        let proj = scene.projector(size);
        let (w, h) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
        self.placed
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let enu = proj.observed(p.middle);
                let fade = on_screen(&proj, enu, p.radius, p.semi_major, (w, h), pixel_ratio)?;
                let mut instance = p.instance;
                instance.centre[3] = (p.scale * fade) as f32;
                Some((i, instance))
            })
            .collect()
    }
}

/// How strongly a photo whose middle is seen at `enu` is drawn (0 to 1),
/// or None if it is off screen or its object too small there.
fn on_screen(
    proj: &Projector,
    enu: Vec3,
    radius: f64,
    semi_major: f64,
    (w, h): (f64, f64),
    pixel_ratio: f64,
) -> Option<f64> {
    let (x, y) = proj.enu_to_pixels(enu)?;
    let reach = proj.angle_to_pixels(enu, radius);
    if x + reach < 0.0 || x - reach > w || y + reach < 0.0 || y - reach > h {
        return None;
    }
    let semi_px = proj.angle_to_pixels(enu, semi_major) / pixel_ratio.max(0.1);
    let t = ((semi_px - FADE_FROM_PX) / (FADE_TO_PX - FADE_FROM_PX)).clamp(0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    (fade > 0.0).then_some(fade)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn the_shader_knows_the_grid() {
        let wgsl = include_str!("shaders/photos.wgsl");
        assert!(wgsl.contains(&format!("const GRID: u32 = {GRID}u;")));
        assert_eq!(size_of::<PhotoInstance>(), 80);
        let deepsky = include_str!("shaders/deepsky.wgsl");
        assert!(deepsky.contains(&format!("const PHOTO_FADE_FROM: f32 = {FADE_FROM_PX:.1};")));
        assert!(deepsky.contains(&format!("const PHOTO_FADE_TO: f32 = {FADE_TO_PX:.1};")));
    }

    #[test]
    fn photos_fade_in_as_they_grow_and_leave_with_the_screen() {
        let eop = sky_core::time::EarthOrientation::default();
        let frame = sky_core::SkyFrame::new(2_451_545.0, &sky_core::Observer::from_degrees(0.0, 0.0), &eop, None, None);
        let size = (1000.0, 800.0);
        let ahead = Vec3::new(0.0, 1.0, 0.0); // due north on the horizon
        let fade = |fov: f64, enu: Vec3| {
            let camera = Camera::from_degrees(0.0, 0.0, fov);
            let proj = Projector::new(&camera, &frame, (1000, 800), 0.0);
            on_screen(&proj, enu, 0.5f64.to_radians(), 0.25f64.to_radians(), size, 1.0)
        };
        // Half a degree across: a speck in a wide field, all there in a
        // narrow one, and nothing when it is behind the viewer.
        assert_eq!(fade(120.0, ahead), None);
        assert!(fade(30.0, ahead).is_some_and(|f| f > 0.0 && f < 1.0), "{:?}", fade(30.0, ahead));
        assert_eq!(fade(5.0, ahead), Some(1.0));
        assert_eq!(fade(5.0, Vec3::new(0.0, -1.0, 0.0)), None);
        assert_eq!(fade(5.0, Vec3::new(1.0, 0.0, 0.0)), None, "off to the side");
    }
}
