// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! What to draw this frame, and the uniforms the shaders read.
//!
//! The renderer knows nothing about the app's state or interface: the app
//! describes each frame as a `Scene` and hands it over.

use crate::camera::{Camera, Projector};
use bytemuck::{Pod, Zeroable};
use sky_catalog::SkyData;
use sky_core::sky_quality::SkyQuality;
use sky_core::{Body, Mat3, Moon, SkyFrame, Vec3};
use sky_ephem::{BodyView, MoonView};

pub const FLAG_GROUND: u32 = 1;
pub const FLAG_ALTAZ_GRID: u32 = 2;
pub const FLAG_EQ_GRID: u32 = 4;
pub const FLAG_FIGURES: u32 = 8;
pub const FLAG_SELECTION: u32 = 16;
pub const FLAG_BOUNDARIES: u32 = 32;
pub const FLAG_DEEPSKY: u32 = 64;
pub const FLAG_PHOTOS: u32 = 128;

/// How much fainter than the stars' limit a deep-sky symbol is still
/// drawn: a chart marks objects the eye alone would miss, and more of
/// them as the field narrows. 1.5 magnitudes in fields of 60° and wider,
/// rising to 3 at 15° and narrower. The shader reads it from the uniforms.
pub fn deep_sky_headroom(camera: &Camera) -> f64 {
    (1.5 + 0.75 * (60.0 / camera.fov.to_degrees()).log2()).clamp(1.5, 3.0)
}
/// Smallest drawn radius of a deep-sky symbol, logical pixels. Mirrors
/// MIN_RADIUS in deepsky.wgsl.
pub const DEEP_SKY_MIN_RADIUS: f64 = 4.5;

/// What is shown on the sky.
#[derive(Clone, Copy, Debug)]
pub struct Toggles {
    pub stars: bool,
    /// Galaxies, clusters and nebulae.
    pub deep_sky: bool,
    pub milky_way: bool,
    /// Photographs of galaxies, clusters and nebulae, where the sky data
    /// has them.
    pub photos: bool,
    /// Mercury to Neptune, and the dwarf planet Pluto.
    pub planets: bool,
    pub sun_and_moon: bool,
    pub star_names: bool,
    pub constellation_names: bool,
    /// Names of the Sun, Moon and planets.
    pub planet_names: bool,
    pub deep_sky_names: bool,
    /// N, NE, E and so on along the horizon.
    pub compass: bool,
    pub ground: bool,
    pub altaz_grid: bool,
    pub equatorial_grid: bool,
    pub figures: bool,
    /// The IAU constellation boundaries.
    pub boundaries: bool,
    /// The lit sky of day and twilight; off shows the stars as if the air
    /// were not there.
    pub atmosphere: bool,
}

/// The light of the sky this frame, worked out on the CPU (atmosphere.rs).
#[derive(Clone, Copy, Debug)]
pub struct SkyLight {
    /// Direction in the local frame (true, before refraction) and
    /// illuminance above the air in lux, of the Sun and the Moon.
    pub sun: (Vec3, f64),
    pub moon: Option<(Vec3, f64)>,
    /// The observer's distance from the Earth's centre, km.
    pub radius_km: f64,
    /// Display value per cd/m², for the brightness the eye has adapted to.
    pub exposure: f64,
    /// Luminance of the ground, cd/m².
    pub ground: f64,
}

/// What the user has picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selection {
    /// Index into the star catalogue.
    Star(usize),
    Body(Body),
    /// Index into the deep-sky objects.
    DeepSky(usize),
    Moon(Moon),
}

/// One frame's worth of everything the renderer needs.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub data: &'a SkyData,
    pub frame: &'a SkyFrame,
    /// The Sun, Moon and planets this frame (empty without an ephemeris).
    pub bodies: &'a [BodyView],
    /// The planets' major moons this frame (empty without moons.bin).
    pub moons: &'a [MoonView],
    pub camera: &'a Camera,
    pub toggles: Toggles,
    pub star_brightness: f32,
    pub star_saturation: f32,
    pub selected: Option<Selection>,
    /// The observer's night sky (light pollution) and eyes. Used only
    /// while the atmosphere is drawn.
    pub sky_quality: SkyQuality,
    /// Magnitudes added to the faintest star given a name: negative names
    /// fewer stars, positive more.
    pub name_depth: f64,
    /// A body turned by hand to look round it: the turn, in view space
    /// (x right, y up, z toward the viewer). It is drawn turned so, and lit
    /// from the front.
    pub turn: Option<(Body, Mat3)>,
}

impl Scene<'_> {
    pub fn body(&self, body: Body) -> Option<&BodyView> {
        self.bodies.iter().find(|b| b.body() == body)
    }

    pub fn moon(&self, moon: Moon) -> Option<&MoonView> {
        self.moons.iter().find(|v| v.moon == moon)
    }

    /// True if `body` is drawn. A hidden Sun or Moon still lights the sky.
    pub fn shows(&self, body: Body) -> bool {
        match body {
            Body::Sun | Body::Moon => self.toggles.sun_and_moon,
            _ => self.toggles.planets,
        }
    }

    /// Julian years since the catalogue's epoch, for proper motion.
    pub fn years(&self) -> f64 {
        self.frame.years_since_j2000 + (2000.0 - self.data.catalog.epoch)
    }

    /// The night sky and eyes in effect: the observer's while the
    /// atmosphere is drawn, else a natural sky and standard eyes.
    pub fn effective_sky(&self) -> SkyQuality {
        if self.toggles.atmosphere { self.sky_quality } else { SkyQuality::NATURAL }
    }

    pub fn projector(&self, size: (u32, u32)) -> Projector {
        Projector::new(self.camera, self.frame, size, self.years())
    }
}

/// Mirrors `struct Frame` in shaders/common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FrameUniforms {
    pub icrs_to_enu: [[f32; 4]; 4],
    pub enu_to_view: [[f32; 4]; 4],
    pub view_to_enu: [[f32; 4]; 4],
    /// Local frame → true equator and equinox of date, for the grid.
    pub enu_to_eqd: [[f32; 4]; 4],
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
    /// observer's velocity over c (ICRS axes), √(1 − v²/c²)
    pub aberration: [f32; 4],
    /// unit vector from the Sun to the observer, light-bending scale (rad)
    pub bending: [f32; 4],
    /// observer's position from the Sun in AU (ICRS axes), unused
    pub parallax: [f32; 4],
    /// tan z and tan³ z coefficients (rad), Bennett scale, 1 if on
    pub refraction: [f32; 4],
    /// true direction of the Sun (local frame), illuminance above the air (lux)
    pub sun: [f32; 4],
    /// the same for the Moon; zero illuminance without one
    pub moon: [f32; 4],
    /// exposure, observer's distance from the Earth's centre (km), ground
    /// luminance (cd/m²), 1 if the atmosphere is drawn
    pub sky: [f32; 4],
    /// light pollution at the zenith (cd/m²), magnitudes added to the
    /// eye's limit, deep-sky headroom (magnitudes), unused
    pub night: [f32; 4],
    pub flags: [u32; 4],
}

/// Picks a "nice" grid step a few times smaller than the field. `steps`
/// runs from coarse to fine; the finest is the fallback.
/// Grid spacings in degrees, coarse to fine, down to the narrowest field:
/// degrees, then arcminutes (5′, 2′, 1′), then arcseconds (30″, 10″).
const ANGLE_STEPS: [f64; 15] = [
    30.0,
    15.0,
    10.0,
    5.0,
    2.0,
    1.0,
    0.5,
    0.25,
    0.1,
    5.0 / 60.0,
    2.0 / 60.0,
    1.0 / 60.0,
    30.0 / 3600.0,
    10.0 / 3600.0,
    5.0 / 3600.0,
];
const DEC_STEPS: [f64; 13] =
    [30.0, 10.0, 5.0, 2.0, 1.0, 0.5, 0.25, 0.1, 5.0 / 60.0, 1.0 / 60.0, 30.0 / 3600.0, 10.0 / 3600.0, 5.0 / 3600.0];
/// Right ascension steps are whole hours, minutes and seconds of time.
const RA_STEPS: [f64; 10] = [30.0, 15.0, 7.5, 2.5, 1.25, 0.25, 1.0 / 24.0, 1.0 / 120.0, 1.0 / 240.0, 1.0 / 1200.0];

fn grid_step(fov_deg: f64, steps: &[f64]) -> f64 {
    let target = fov_deg / 5.0;
    steps.iter().copied().find(|&s| s <= target).or(steps.last().copied()).unwrap_or(1.0)
}

/// The Milky Way map's calibration, as `tools/pipeline/milkyway.py` writes
/// it: a linear value of 0.8 is 20.3 magnitudes per square arcsecond, the
/// star clouds of Sagittarius (Leinert and others 1998).
const MILKY_WAY_REFERENCE_VALUE: f64 = 0.8;
const MILKY_WAY_REFERENCE_MAG: f64 = 20.3;

/// The dark-adapted eye sees faint, broad light such as the Milky Way's or
/// a nebula's far more strongly than a screen showing its luminance does (a
/// screen's night sky is nearly black). This gain, a perceptual choice like
/// `POLLUTION_KEPT` in the star shader, not a measurement, brings it back
/// to how it looks from a dark site, while twilight, moonlight and light
/// pollution still hide it in proportion.
const FAINT_LIGHT_SEEN: f64 = 3.0;

/// Luminance, cd/m², drawn for a linear value of 1 in the Milky Way map.
pub fn milky_way_scale() -> f64 {
    sky_core::sky_quality::luminance_of_surface_brightness(MILKY_WAY_REFERENCE_MAG) / MILKY_WAY_REFERENCE_VALUE
        * FAINT_LIGHT_SEEN
}

/// Luminance, cd/m², drawn for a linear value of 1 in a photo whose mean
/// over its object is `mean`, so that mean is drawn at the object's
/// `surface` brightness (magnitudes per square arcsecond).
pub fn photo_scale(surface: f64, mean: f64) -> f64 {
    surface_luminance(surface) / mean.max(1e-6)
}

/// Luminance, cd/m², drawn for a surface of `surface` magnitudes per
/// square arcsecond: a photo's or a glow's, as faint light is seen.
pub(crate) fn surface_luminance(surface: f64) -> f64 {
    sky_core::sky_quality::luminance_of_surface_brightness(surface) * FAINT_LIGHT_SEEN
}

pub fn build_uniforms(scene: &Scene, size: (u32, u32), pixel_ratio: f64, light: &SkyLight) -> FrameUniforms {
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
        (t.boundaries, FLAG_BOUNDARIES),
        (t.deep_sky, FLAG_DEEPSKY),
        (t.photos, FLAG_PHOTOS),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .fold(0, |acc, (_, bit)| acc | bit);

    let mut selection = [0.0; 4];
    let proj = scene.projector(size);
    // The ring sits 14 px out from a star, and just outside a body's disc.
    let ring = match scene.selected {
        Some(Selection::Star(i)) if t.stars => scene.data.catalog.stars.get(i).map(|s| (proj.star_observed(s), 0.0)),
        Some(Selection::Body(b)) if scene.shows(b) => {
            scene.body(b).map(|v| (v.observed, proj.angle_to_pixels(v.observed, v.angular_radius)))
        }
        Some(Selection::Moon(m)) if scene.shows(m.planet()) => {
            scene.moon(m).map(|v| (v.observed, proj.angle_to_pixels(v.observed, v.angular_radius)))
        }
        Some(Selection::DeepSky(i)) if t.deep_sky => scene.data.deep_sky.get(i).map(|d| {
            let enu = proj.observed(Vec3::from_f32(d.dir));
            (enu, deep_sky_radius_px(&proj, enu, d, pixel_ratio))
        }),
        _ => None,
    };
    if let Some((enu, disc_px)) = ring
        && let Some(px) = proj.enu_to_pixels(enu)
    {
        let (nx, ny) = proj.to_ndc(px);
        let radius = (14.0 * pixel_ratio).max(disc_px + 8.0 * pixel_ratio);
        selection = [nx as f32, ny as f32, radius as f32, 0.0];
        flags |= FLAG_SELECTION;
    }

    let a = &frame.astrometry;
    let r = &frame.refraction;
    let on = if r.is_none() { 0.0 } else { 1.0 };
    FrameUniforms {
        icrs_to_enu: frame.icrs_to_enu.to_gpu_mat4(),
        enu_to_view: enu_to_view.to_gpu_mat4(),
        view_to_enu: view_to_enu.to_gpu_mat4(),
        enu_to_eqd: frame.eq_to_enu.transpose().to_gpu_mat4(),
        viewport: [w as f32, h as f32, (1.0 / w) as f32, (1.0 / h) as f32],
        proj: [camera.proj_scale() as f32, (w / h) as f32, camera.fov as f32, pixel_ratio as f32],
        stars: [scene.years() as f32, camera.magnitude_limit() as f32, scene.star_brightness, scene.star_saturation],
        grid: [
            grid_step(fov_deg, &ANGLE_STEPS) as f32,
            grid_step(fov_deg, &DEC_STEPS) as f32,
            grid_step(fov_deg, &RA_STEPS) as f32,
            0.0,
        ],
        selection,
        aberration: with_w(a.velocity, a.inv_lorentz),
        bending: with_w(a.from_sun, a.bending),
        parallax: with_w(a.position, 0.0),
        refraction: [r.a as f32, r.b as f32, r.low as f32, on],
        sun: with_w(light.sun.0, light.sun.1),
        moon: light.moon.map_or([0.0; 4], |(d, e)| with_w(d, e)),
        sky: [
            light.exposure as f32,
            light.radius_km as f32,
            light.ground as f32,
            if scene.toggles.atmosphere { 1.0 } else { 0.0 },
        ],
        night: {
            let q = scene.effective_sky();
            let milky_way = if t.milky_way { milky_way_scale() } else { 0.0 };
            [q.artificial() as f32, q.eye as f32, deep_sky_headroom(camera) as f32, milky_way as f32]
        },
        flags: [flags, 0, 0, 0],
    }
}

fn with_w(v: Vec3, w: f64) -> [f32; 4] {
    let [x, y, z] = v.to_f32();
    [x, y, z, w as f32]
}

/// What a click at a pixel picks: a body whose disc (or `radius` pixels
/// around it) contains the point, else the nearest drawn star within
/// `radius` pixels. Brighter stars win ties within a few pixels, so a
/// click near a bright star selects it.
pub fn pick(scene: &Scene, size: (u32, u32), at: (f64, f64), radius: f64) -> Option<Selection> {
    let proj = scene.projector(size);
    let distance = |p: (f64, f64)| ((p.0 - at.0).powi(2) + (p.1 - at.1).powi(2)).sqrt();
    let body = scene
        .bodies
        .iter()
        .filter(|v| scene.shows(v.body()))
        .filter(|v| !(scene.toggles.ground && v.observed.z < 0.0))
        .filter_map(|v| {
            let d = distance(proj.enu_to_pixels(v.observed)?);
            let disc = proj.angle_to_pixels(v.observed, v.angular_radius);
            (d <= radius.max(disc + 4.0)).then_some((d - disc, v.body()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    // A moon is picked over its planet only when the click is nearer to it.
    let moon = scene
        .moons
        .iter()
        .filter(|v| scene.shows(v.moon.planet()))
        .filter(|v| !(scene.toggles.ground && v.observed.z < 0.0))
        .filter_map(|v| {
            let d = distance(proj.enu_to_pixels(v.observed)?);
            let disc = proj.angle_to_pixels(v.observed, v.angular_radius);
            (d <= radius.max(disc + 4.0)).then_some((d - disc, v.moon))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    match (body, moon) {
        (Some((db, _)), Some((dm, m))) if dm < db => return Some(Selection::Moon(m)),
        (None, Some((_, m))) => return Some(Selection::Moon(m)),
        (Some((_, b)), _) => return Some(Selection::Body(b)),
        (None, None) => {}
    }

    if !scene.toggles.stars {
        return pick_deep_sky(scene, &proj, at, radius);
    }
    let limit = scene.camera.magnitude_limit() as f32;
    let mut best: Option<(f64, usize)> = None;
    for (i, star) in scene.data.catalog.stars.iter().enumerate() {
        if star.vmag > limit {
            break; // sorted brightest first
        }
        let enu = proj.star_observed(star);
        if scene.toggles.ground && enu.z < 0.0 {
            continue; // hidden by the ground, as in the shader
        }
        let Some(p) = proj.enu_to_pixels(enu) else { continue };
        let d = distance(p);
        // Favour bright stars: each magnitude brighter counts as 1.5 px closer.
        let score = d + 1.5 * f64::from(star.vmag);
        if d <= radius && best.is_none_or(|(s, _)| score < s) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| Selection::Star(i)).or_else(|| pick_deep_sky(scene, &proj, at, radius))
}

/// Semi-major axis of a deep-sky object, radians.
pub fn deep_sky_semi_major(d: &sky_catalog::DeepSky) -> f64 {
    f64::from(d.major).to_radians() / 120.0
}

/// How big an object's symbol is drawn, in pixels from its centre.
fn deep_sky_radius_px(proj: &Projector, enu: Vec3, d: &sky_catalog::DeepSky, pixel_ratio: f64) -> f64 {
    proj.angle_to_pixels(enu, deep_sky_semi_major(d)).max(DEEP_SKY_MIN_RADIUS * pixel_ratio)
}

/// The deep-sky object a click picks: one whose centre is within
/// `radius` pixels (the nearest), else the smallest whose symbol holds the
/// point. Only objects drawn in this field count.
fn pick_deep_sky(scene: &Scene, proj: &Projector, at: (f64, f64), radius: f64) -> Option<Selection> {
    if !scene.toggles.deep_sky {
        return None;
    }
    let limit = scene.camera.magnitude_limit() + deep_sky_headroom(scene.camera);
    let pixel_ratio = radius / 14.0;
    let mut near: Option<(f64, usize)> = None;
    let mut inside: Option<(f64, usize)> = None;
    for (i, d) in scene.data.deep_sky.iter().enumerate() {
        if f64::from(d.visual()) > limit {
            continue;
        }
        let enu = proj.observed(Vec3::from_f32(d.dir));
        if scene.toggles.ground && enu.z < 0.0 {
            continue;
        }
        let Some(p) = proj.enu_to_pixels(enu) else { continue };
        let dist = ((p.0 - at.0).powi(2) + (p.1 - at.1).powi(2)).sqrt();
        let size = deep_sky_radius_px(proj, enu, d, pixel_ratio);
        if dist <= radius && near.is_none_or(|(best, _)| dist < best) {
            near = Some((dist, i));
        } else if dist <= size && inside.is_none_or(|(best, _)| size < best) {
            inside = Some((size, i));
        }
    }
    near.or(inside).map(|(_, i)| Selection::DeepSky(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_have_the_layout_wgsl_expects() {
        // Four matrices and fourteen vectors, with nothing between them.
        assert_eq!(size_of::<FrameUniforms>(), 4 * 64 + 14 * 16);
    }

    #[test]
    fn clicks_pick_deep_sky_objects() {
        use sky_catalog::{DeepSky, DeepSkyKind, SkyData, StarCatalog};
        use sky_core::Observer;
        let eop = sky_core::time::EarthOrientation::default();
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(0.0, 0.0), &eop, None, None);
        // A large galaxy straight overhead.
        let overhead = (frame.icrs_to_enu.transpose() * Vec3::new(0.0, 0.0, 1.0)).normalize();
        let galaxy = DeepSky {
            id: "NGC 1".into(),
            kind: DeepSkyKind::Galaxy,
            dir: overhead.to_f32(),
            major: 120.0,
            minor: 60.0,
            pa: None,
            vmag: Some(6.0),
            bmag: None,
            surface: None,
            hubble: String::new(),
            constellation: String::new(),
            messier: None,
            names: Vec::new(),
            aliases: Vec::new(),
        };
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: Vec::new() },
            names: Default::default(),
            constellations: Vec::new(),
            boundaries: None,
            designations: Default::default(),
            deep_sky: vec![galaxy],
            earth: eop,
            warnings: Vec::new(),
        };
        let camera = Camera::from_degrees(0.0, 90.0, 30.0);
        let on = |deep_sky| Toggles {
            stars: true,
            deep_sky,
            milky_way: true,
            photos: true,
            planets: true,
            sun_and_moon: true,
            star_names: true,
            constellation_names: true,
            planet_names: true,
            deep_sky_names: true,
            compass: true,
            ground: true,
            altaz_grid: false,
            equatorial_grid: false,
            figures: false,
            boundaries: false,
            atmosphere: false,
        };
        let scene = |deep_sky| Scene {
            data: &data,
            frame: &frame,
            bodies: &[],
            moons: &[],
            camera: &camera,
            toggles: on(deep_sky),
            star_brightness: 1.0,
            star_saturation: 0.6,
            selected: None,
            sky_quality: SkyQuality::NATURAL,
            name_depth: 0.0,
            turn: None,
        };
        let size = (1000, 800);
        let centre = scene(true).projector(size).enu_to_pixels(frame.observed(overhead)).unwrap();
        assert_eq!(pick(&scene(true), size, centre, 14.0), Some(Selection::DeepSky(0)), "on its centre");
        // 2° wide in a 30° field of 800 px: about 26 px to the end of its
        // long axis, so 20 px off-centre is still inside the symbol.
        let off = (centre.0, centre.1 + 20.0);
        let near_edge =
            pick(&scene(true), size, (centre.0 + 20.0, centre.1), 14.0).or_else(|| pick(&scene(true), size, off, 14.0));
        assert_eq!(near_edge, Some(Selection::DeepSky(0)), "inside its symbol");
        assert_eq!(pick(&scene(true), size, (centre.0 + 300.0, centre.1), 14.0), None, "far away");
        assert_eq!(pick(&scene(false), size, centre, 14.0), None, "switched off");
    }

    #[test]
    fn more_deep_sky_as_the_field_narrows() {
        let at = |fov: f64| deep_sky_headroom(&Camera::from_degrees(180.0, 30.0, fov));
        assert_eq!(at(100.0), 1.5);
        assert!((at(60.0) - 1.5).abs() < 1e-9);
        assert!((at(30.0) - 2.25).abs() < 1e-9);
        assert_eq!(at(15.0), 3.0);
        assert_eq!(at(1.0), 3.0);
    }

    #[test]
    fn grid_steps_shrink_with_the_field() {
        let steps = [30.0, 15.0, 10.0, 5.0];
        assert_eq!(grid_step(180.0, &steps), 30.0);
        assert_eq!(grid_step(60.0, &steps), 10.0);
        assert_eq!(grid_step(1.0, &steps), 5.0, "finest step is the fallback");
        assert_eq!(grid_step(1.0, &[]), 1.0);
    }
}
