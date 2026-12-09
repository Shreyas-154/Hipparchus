// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! What to draw this frame, and the uniforms the shaders read.
//!
//! The renderer knows nothing about the app's state or interface: the app
//! describes each frame as a `Scene` and hands it over.

use crate::camera::{Camera, Projector};
use bytemuck::{Pod, Zeroable};
use sky_catalog::SkyData;
use sky_core::SkyFrame;

pub const FLAG_GROUND: u32 = 1;
pub const FLAG_ALTAZ_GRID: u32 = 2;
pub const FLAG_EQ_GRID: u32 = 4;
pub const FLAG_FIGURES: u32 = 8;
pub const FLAG_SELECTION: u32 = 16;

/// What is shown on the sky.
#[derive(Clone, Copy, Debug)]
pub struct Toggles {
    pub ground: bool,
    pub altaz_grid: bool,
    pub equatorial_grid: bool,
    pub figures: bool,
}

/// One frame's worth of everything the renderer needs.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub data: &'a SkyData,
    pub frame: &'a SkyFrame,
    pub camera: &'a Camera,
    pub toggles: Toggles,
    pub star_brightness: f32,
    pub star_saturation: f32,
    /// Index into the catalogue.
    pub selected: Option<usize>,
}

impl Scene<'_> {
    /// Julian years since the catalogue's epoch, for proper motion.
    pub fn years(&self) -> f64 {
        self.frame.years_since_j2000 + (2000.0 - self.data.catalog.epoch)
    }

    pub fn projector(&self, size: (u32, u32)) -> Projector {
        Projector::new(self.camera, self.frame, size, self.years())
    }
}

/// Mirrors `struct Frame` in shaders/common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FrameUniforms {
    pub icrs_to_view: [[f32; 4]; 4],
    pub icrs_to_enu: [[f32; 4]; 4],
    pub view_to_enu: [[f32; 4]; 4],
    pub view_to_eqd: [[f32; 4]; 4],
    /// width, height, 1/width, 1/height (pixels)
    pub viewport: [f32; 4],
    /// stereographic scale, aspect (w/h), fov (rad), pixel ratio
    pub proj: [f32; 4],
    /// years since catalogue epoch, magnitude limit, brightness, saturation
    pub stars: [f32; 4],
    /// alt-az step, declination step, RA step (degrees), unused
    pub grid: [f32; 4],
    /// selected star NDC x, y, ring radius (px), unused
    pub selection: [f32; 4],
    pub flags: [u32; 4],
}

/// Picks a "nice" grid step a few times smaller than the field. `steps`
/// runs from coarse to fine; the finest is the fallback.
fn grid_step(fov_deg: f64, steps: &[f64]) -> f64 {
    let target = fov_deg / 5.0;
    steps.iter().copied().find(|&s| s <= target).or(steps.last().copied()).unwrap_or(1.0)
}

pub fn build_uniforms(scene: &Scene, size: (u32, u32), pixel_ratio: f64) -> FrameUniforms {
    let (w, h) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
    let camera = scene.camera;
    let frame = scene.frame;
    let enu_to_view = camera.enu_to_view();
    let view_to_enu = enu_to_view.transpose();
    let fov_deg = camera.fov.to_degrees();

    let t = &scene.toggles;
    let mut flags = [
        (t.ground, FLAG_GROUND),
        (t.altaz_grid, FLAG_ALTAZ_GRID),
        (t.equatorial_grid, FLAG_EQ_GRID),
        (t.figures, FLAG_FIGURES),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .fold(0, |acc, (_, bit)| acc | bit);

    let mut selection = [0.0; 4];
    if let Some(star) = scene.selected.and_then(|i| scene.data.catalog.stars.get(i)) {
        let proj = scene.projector(size);
        if let Some(px) = proj.star_pixels(star) {
            let (nx, ny) = proj.to_ndc(px);
            selection = [nx as f32, ny as f32, (14.0 * pixel_ratio) as f32, 0.0];
            flags |= FLAG_SELECTION;
        }
    }

    FrameUniforms {
        icrs_to_view: (enu_to_view * frame.icrs_to_enu).to_gpu_mat4(),
        icrs_to_enu: frame.icrs_to_enu.to_gpu_mat4(),
        view_to_enu: view_to_enu.to_gpu_mat4(),
        view_to_eqd: (frame.eq_to_enu.transpose() * view_to_enu).to_gpu_mat4(),
        viewport: [w as f32, h as f32, (1.0 / w) as f32, (1.0 / h) as f32],
        proj: [camera.proj_scale() as f32, (w / h) as f32, camera.fov as f32, pixel_ratio as f32],
        stars: [scene.years() as f32, camera.magnitude_limit() as f32, scene.star_brightness, scene.star_saturation],
        grid: [
            grid_step(fov_deg, &[30.0, 15.0, 10.0, 5.0, 2.0, 1.0, 0.5, 0.25, 0.1]) as f32,
            grid_step(fov_deg, &[30.0, 10.0, 5.0, 2.0, 1.0, 0.5, 0.25, 0.1]) as f32,
            // RA steps are whole hours and minutes of time, in degrees.
            grid_step(fov_deg, &[30.0, 15.0, 7.5, 2.5, 1.25, 0.25]) as f32,
            0.0,
        ],
        selection,
        flags: [flags, 0, 0, 0],
    }
}

/// Nearest drawn star to a pixel, within `radius` pixels. Brighter stars
/// win ties within a few pixels so a click near a bright star selects it.
pub fn pick_star(scene: &Scene, size: (u32, u32), at: (f64, f64), radius: f64) -> Option<usize> {
    let proj = scene.projector(size);
    let limit = scene.camera.magnitude_limit() as f32;
    let mut best: Option<(f64, usize)> = None;
    for (i, star) in scene.data.catalog.stars.iter().enumerate() {
        if star.vmag > limit {
            break; // sorted brightest first
        }
        let Some((x, y)) = proj.star_pixels(star) else { continue };
        let d = ((x - at.0).powi(2) + (y - at.1).powi(2)).sqrt();
        // Favour bright stars: each magnitude brighter counts as 1.5 px closer.
        let score = d + 1.5 * f64::from(star.vmag);
        if d <= radius && best.is_none_or(|(s, _)| score < s) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_steps_shrink_with_the_field() {
        let steps = [30.0, 15.0, 10.0, 5.0];
        assert_eq!(grid_step(180.0, &steps), 30.0);
        assert_eq!(grid_step(60.0, &steps), 10.0);
        assert_eq!(grid_step(1.0, &steps), 5.0, "finest step is the fallback");
        assert_eq!(grid_step(1.0, &[]), 1.0);
    }
}
