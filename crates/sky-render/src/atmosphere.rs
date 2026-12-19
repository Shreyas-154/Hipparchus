// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lit sky on the GPU, and the light of the sky on the CPU.
//!
//! `sky_core::scattering` computes two tables once (transmittance and
//! multiple scattering); they are uploaded here, and each frame a small
//! pass draws the sky-view table from them: the sky's luminance in every
//! direction, lit by the Sun and the Moon (shaders/skyview.wgsl). The main
//! pass samples it behind the stars, to dim the stars, and in front of the
//! discs. On the CPU, the same model sets the eye's adaptation and the
//! light on the ground.

use crate::scene::{Scene, SkyLight};
use sky_core::frames::enu_from_altaz;
use sky_core::scattering::{
    GROUND_KM, Light, NIGHT_SKY_ILLUMINANCE, NIGHT_SKY_ZENITH, Rgb, Scattering, Table, illuminance_of_magnitude,
    luminance, naked_eye_limit, night_glow, night_sky,
};
use sky_core::{Body, Vec3};
use sky_ephem::BodyView;
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;

/// Faintest magnitude drawn in a field whose own limit is `field_limit`,
/// against a sky of `sky` cd/m², for eyes `eye` magnitudes keener than
/// the standard observer's: the eye's limit there, deepened by zoom (a
/// narrow field gathers more light per star than per square degree of
/// sky), but never cut by a wide field. Mirrors `visible_limit` in
/// air.wgsl.
pub fn visible_limit(field_limit: f64, sky: f64, eye: f64) -> f64 {
    let dark = naked_eye_limit(NIGHT_SKY_ZENITH);
    field_limit.min(naked_eye_limit(sky) + eye + (field_limit - dark).max(0.0))
}

/// Display value per cd/m² for an eye adapted to `luminance`: k L^−p. The
/// eye adapts only partly, so the day sky is bright, twilight darkens
/// through every shade, and a dark night stays dark. p and k are chosen so
/// that a day sky of 5000 cd/m² shows at about 0.6 and the moonless night
/// sky at about 0.002.
fn exposure(adaptation: f64) -> f64 {
    0.044 * adaptation.max(1e-7).powf(-EXPOSURE_POWER)
}
const EXPOSURE_POWER: f64 = 0.646;

/// What a surface's mean is shown at when the eye has adapted to it:
/// 1 − e^−0.6, about 0.45 in linear light (0.7 on screen). Brighter, and a
/// coloured surface such as Mars, already at the edge of what a screen
/// shows, would fade toward white.
const ADAPTED_SHOWING: f64 = 0.6;

/// The adaptation at which a surface of `luminance` cd/m² is shown at
/// `ADAPTED_SHOWING`: `exposure` solved for it.
fn adapted_to(luminance: f64) -> f64 {
    (0.044 * luminance.max(1e-12) / ADAPTED_SHOWING).powf(1.0 / EXPOSURE_POWER)
}

/// How far the eye adapts to a disc filling `share` of the view: not at all
/// while it is a speck, fully once it fills a hundredth of the view (Mars
/// a tenth of the field's height across, as at the eyepiece of a telescope;
/// the Moon in a field 5° high). A Moon in a 10° field leaves the eye
/// almost dark-adapted.
fn disc_hold(share: f64) -> f64 {
    let t = ((share - HOLD_FROM) / (HOLD_FULL - HOLD_FROM)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
const HOLD_FROM: f64 = 0.0005;
const HOLD_FULL: f64 = 0.01;

/// Luminance of the lit surface of the Sun, Moon or a planet, above the
/// air, cd/m²: its illuminance (from its magnitude) spread over the lit
/// part of its disc.
pub(crate) fn surface_luminance(v: &BodyView) -> f64 {
    let disc = PI * v.angular_radius * v.angular_radius;
    let lit = if v.body() == Body::Sun { 1.0 } else { v.sighting.illuminated().max(0.02) };
    illuminance_of_magnitude(v.magnitude) / (disc * lit).max(1e-30)
}

/// Fraction of light the ground reflects (grass, soil).
const GROUND_REFLECTANCE: f64 = 0.15;
/// The lowest an observer is taken to be, km; keeps the horizon tests of
/// the shaders stable in single precision.
const MIN_HEIGHT_KM: f64 = 0.01;
const SKY_VIEW_SIZE: (u32, u32) = (256, 128);
const TABLE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The sky's luminance on a coarse grid of directions above the horizon,
/// for deciding on the CPU what is visible (labels).
const GRID: (usize, usize) = (32, 12);

/// What the CPU worked out for one set of lights.
struct Lit {
    key: [i64; 9],
    atmosphere: bool,
    illuminance: f64,
    /// Luminance, cd/m², rows from the horizon up (elevation = v² · 90°).
    grid: Vec<f64>,
}

/// The CPU half: the model, and what it last worked out.
pub(crate) struct SkyLighting {
    pub scattering: Scattering,
    /// Recomputed only when the lights move or the atmosphere is toggled.
    cache: RefCell<Option<Lit>>,
    /// Light pollution at the zenith, cd/m², as of the last call to `light`.
    artificial: Cell<f64>,
}

impl SkyLighting {
    pub fn new() -> Self {
        Self { scattering: Scattering::new(), cache: RefCell::new(None), artificial: Cell::new(0.0) }
    }

    /// The sky's luminance in direction `enu`, cd/m², as of the last call
    /// to `light`: scattered light, the natural night sky and light
    /// pollution.
    pub fn sky_luminance(&self, enu: Vec3) -> f64 {
        let elevation = enu.z.clamp(-1.0, 1.0).asin();
        let night = night_sky(elevation) + self.artificial.get() * night_glow(elevation);
        let cache = self.cache.borrow();
        let Some(lit) = cache.as_ref().filter(|l| l.atmosphere) else { return night };
        let (w, h) = GRID;
        let u = (enu.x.atan2(enu.y) / (2.0 * PI)).rem_euclid(1.0) * w as f64 - 0.5;
        let v = (elevation.max(0.0) / (PI / 2.0)).sqrt() * h as f64 - 0.5;
        let (x0, y0) = (u.floor(), v.floor().clamp(0.0, (h - 1) as f64));
        let (fx, fy) = (u - x0, (v - y0).clamp(0.0, 1.0));
        let y1 = (y0 as usize + 1).min(h - 1);
        let at = |x: f64, y: usize| lit.grid[y * w + (x as i64).rem_euclid(w as i64) as usize];
        let row = |y: usize| at(x0, y) * (1.0 - fx) + at(x0 + 1.0, y) * fx;
        row(y0 as usize) * (1.0 - fy) + row(y1) * fy + night
    }

    /// The light of the sky for this frame, and the exposure of an eye
    /// adapted to a view `aspect` times as wide as it is tall.
    pub fn light(&self, scene: &Scene, aspect: f64) -> SkyLight {
        let frame = scene.frame;
        let radius_km = GROUND_KM + (frame.observer.height / 1000.0).max(MIN_HEIGHT_KM);
        let sun = match scene.body(Body::Sun) {
            Some(v) => (v.topocentric, illuminance_of_magnitude(v.magnitude)),
            // Without an ephemeris the Sun is where the Earth's orbit puts it.
            None => (frame.icrs_to_enu * (-frame.astrometry.from_sun), illuminance_of_magnitude(-26.74)),
        };
        let moon = scene.body(Body::Moon).map(|v| (v.topocentric, illuminance_of_magnitude(v.magnitude)));
        let lights: Vec<Light> = [Some(sun), moon]
            .into_iter()
            .flatten()
            .map(|(direction, illuminance)| Light { direction, illuminance })
            .collect();

        // The eye adapts to the sky where the view is centred (or just above
        // the horizon when looking at the ground).
        let cam = scene.camera;
        let elevation = cam.altitude.max(2f64.to_radians());
        let toward = enu_from_altaz(elevation, cam.azimuth);
        // Light pollution lights the sky like a second night sky, and the
        // ground as the natural night sky does, in proportion.
        let artificial = scene.effective_sky().artificial();
        self.artificial.set(artificial);
        let illuminance = self.update(radius_km, &lights, scene.toggles.atmosphere)
            + NIGHT_SKY_ILLUMINANCE * artificial / NIGHT_SKY_ZENITH;
        let sky = artificial * night_glow(elevation)
            + if scene.toggles.atmosphere {
                luminance(self.scattering.background(radius_km, toward, &lights))
            } else {
                night_sky(elevation)
            };
        // Looking at a disc that fills the view, the eye adapts to it.
        let (hold, disc) = self.discs_in_view(scene, aspect, radius_km);
        let adaptation = (sky.max(1e-12).ln() * (1.0 - hold) + disc.max(sky).max(1e-12).ln() * hold).exp();
        SkyLight { sun, moon, radius_km, exposure: exposure(adaptation), ground: GROUND_REFLECTANCE / PI * illuminance }
    }

    /// The disc of the Sun, Moon or a planet the eye adapts to, if one
    /// fills enough of the view: how far it holds the eye (0 to 1), and the
    /// adaptation that shows its lit surface bright but with its detail.
    /// Through a telescope the eye adapts to the Moon, so its seas show and
    /// its night side is dark, rather than a grey glare.
    fn discs_in_view(&self, scene: &Scene, aspect: f64, radius_km: f64) -> (f64, f64) {
        let cam = scene.camera;
        let centre = enu_from_altaz(cam.altitude, cam.azimuth);
        let tall = cam.fov.min(PI);
        let wide = (2.0 * (aspect.max(1e-3) * (tall / 2.0).tan()).atan()).min(PI);
        // The solid angle of the view, as a rectangle on the sky.
        let view = 4.0 * ((tall / 2.0).sin() * (wide / 2.0).sin()).asin();
        let mut held = (0.0, 0.0);
        for v in scene.bodies.iter().filter(|v| scene.shows(v.body())) {
            let r = v.angular_radius;
            if r <= 0.0 {
                continue;
            }
            // How much of the disc is inside the view, taken as the circle
            // its height spans.
            let inside = ((tall / 2.0 + r - centre.angle_to(v.observed)) / (2.0 * r)).clamp(0.0, 1.0);
            let hold = disc_hold(PI * r * r * inside / view);
            if hold <= held.0 {
                continue;
            }
            let through = if scene.toggles.atmosphere {
                luminance(self.transmittance_seen(radius_km, v.topocentric.z))
            } else {
                1.0
            };
            held = (hold, adapted_to(surface_luminance(v) * through));
        }
        held
    }

    /// Works out the ground's illuminance and the sky grid for these
    /// lights, unless they are the ones last seen. Returns the illuminance.
    fn update(&self, radius_km: f64, lights: &[Light], atmosphere: bool) -> f64 {
        // Steps of 0.006° and 1% in brightness are invisible on the ground.
        let mut key = [(radius_km * 100.0).round() as i64, 0, 0, 0, 0, 0, 0, 0, 0];
        for (i, l) in lights.iter().take(2).enumerate() {
            let d = l.direction;
            key[1 + 4 * i..5 + 4 * i].copy_from_slice(&[
                (d.x * 1e4).round() as i64,
                (d.y * 1e4).round() as i64,
                (d.z * 1e4).round() as i64,
                (l.illuminance.max(1e-12).ln() * 100.0).round() as i64,
            ]);
        }
        if let Some(lit) = self.cache.borrow().as_ref()
            && lit.key == key
            && lit.atmosphere == atmosphere
        {
            return lit.illuminance;
        }
        let (illuminance, grid) = if atmosphere {
            let (w, h) = GRID;
            let grid = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let v = (y as f64 + 0.5) / h as f64;
                    let dir = enu_from_altaz(v * v * PI / 2.0, (x as f64 + 0.5) / w as f64 * 2.0 * PI);
                    luminance(self.scattering.sky(radius_km, dir, lights))
                })
                .collect();
            (self.scattering.illuminance(radius_km, lights), grid)
        } else {
            (NIGHT_SKY_ILLUMINANCE, Vec::new())
        };
        *self.cache.borrow_mut() = Some(Lit { key, atmosphere, illuminance, grid });
        illuminance
    }

    /// Fraction of light reaching the observer from a body at true
    /// altitude cosine `mu`. A body refraction lifts above the horizon is
    /// seen along the horizon.
    pub fn transmittance_seen(&self, radius_km: f64, mu: f64) -> Rgb {
        let horizon = -(1.0 - (GROUND_KM / radius_km).powi(2)).max(0.0).sqrt();
        self.scattering.transmittance_to_space(radius_km, mu.max(horizon + 1e-4))
    }
}

/// The GPU half: the tables, the sky-view table and its pass.
pub(crate) struct SkyGpu {
    /// Layout and bind group the main pass uses at group 1.
    pub layout: wgpu::BindGroupLayout,
    pub group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    tables: wgpu::BindGroup,
    sky_view: wgpu::TextureView,
}

impl SkyGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame_layout: &wgpu::BindGroupLayout,
        scattering: &Scattering,
        milky_way: Option<&sky_catalog::SurfaceMap>,
        shader: impl Fn(&str, &str) -> wgpu::ShaderModule,
    ) -> Self {
        let transmittance = upload(device, queue, "transmittance table", &scattering.transmittance);
        let multiple = upload(device, queue, "multiple scattering table", &scattering.multiple);
        let sky_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("sky view"),
                size: wgpu::Extent3d { width: SKY_VIEW_SIZE.0, height: SKY_VIEW_SIZE.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TABLE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());

        let linear = |u: wgpu::AddressMode, label: &str| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: u,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let clamp = linear(wgpu::AddressMode::ClampToEdge, "clamp");
        let around = linear(wgpu::AddressMode::Repeat, "sky view");
        // The Milky Way's glow, with its mip levels; black without the map.
        let limit = device.limits().max_texture_dimension_2d;
        let levels =
            milky_way.map_or_else(|| vec![(1, 1, vec![0, 0, 0, 255])], |m| crate::surfaces::mip_chain(m, limit));
        let milky_way =
            crate::surfaces::upload(device, queue, "Milky Way", wgpu::TextureFormat::Rgba8UnormSrgb, &levels);
        let trilinear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Milky Way"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let texture_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };

        // The sky-view pass reads the two tables.
        let tables_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scattering tables"),
            entries: &[texture_entry(0), texture_entry(1), sampler_entry(2)],
        });
        let tables = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scattering tables"),
            layout: &tables_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&transmittance) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&multiple) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&clamp) },
            ],
        });
        // The main pass reads the sky-view table and the transmittance.
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[
                texture_entry(0),
                texture_entry(1),
                sampler_entry(2),
                sampler_entry(3),
                texture_entry(4),
                sampler_entry(5),
            ],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&sky_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&transmittance) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&around) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&clamp) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&milky_way) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&trilinear) },
            ],
        });

        let module = shader("skyview.wgsl", include_str!("shaders/skyview.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky view"),
            bind_group_layouts: &[Some(frame_layout), Some(&tables_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky view"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_skyview"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_skyview"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TABLE_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { layout, group, pipeline, tables, sky_view }
    }

    /// Draws this frame's sky-view table. The frame uniforms must already
    /// be written.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, frame_group: &wgpu::BindGroup) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky view"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.sky_view,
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
        pass.set_bind_group(0, frame_group, &[]);
        pass.set_bind_group(1, &self.tables, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// A table as an RGBA half-float texture.
fn upload(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, table: &Table) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: table.width as u32, height: table.height as u32, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TABLE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let halves: Vec<u16> =
        table.texels.iter().flat_map(|t| [f16_bits(t[0]), f16_bits(t[1]), f16_bits(t[2]), 0x3c00]).collect();
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&halves),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(table.width as u32 * 8),
            rows_per_image: Some(table.height as u32),
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// IEEE half-precision bits of `x`, rounded to nearest; overflow becomes
/// infinity and tiny values become subnormal or zero.
fn f16_bits(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x007f_ffff;
    if exponent == 0xff {
        return sign | 0x7c00 | if mantissa != 0 { 0x0200 } else { 0 };
    }
    let e = exponent - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = (mantissa | 0x0080_0000) >> (14 - e);
        let round = ((mantissa | 0x0080_0000) >> (13 - e)) & 1;
        return sign | (m + round) as u16;
    }
    let v = ((e as u32) << 10 | (mantissa >> 13)) + ((mantissa >> 12) & 1);
    sign | v.min(0x7c00) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats() {
        assert_eq!(f16_bits(1.0), 0x3c00);
        assert_eq!(f16_bits(0.5), 0x3800);
        assert_eq!(f16_bits(-2.0), 0xc000);
        assert_eq!(f16_bits(65504.0), 0x7bff);
        assert_eq!(f16_bits(1e6), 0x7c00);
        assert_eq!(f16_bits(0.0), 0);
        // The smallest normal half, and a subnormal one.
        assert_eq!(f16_bits(6.103_515_6e-5), 0x0400);
        assert_eq!(f16_bits(5.960_464_5e-8), 0x0001);
        // 1/3 rounds to the nearest half.
        assert_eq!(f16_bits(1.0 / 3.0), 0x3555);
    }

    #[test]
    fn adapting_to_a_surface_shows_it_bright_with_detail() {
        for luminance in [1e-2, 400.0, 3000.0, 2e9] {
            let shown = exposure(adapted_to(luminance)) * luminance;
            assert!((shown - ADAPTED_SHOWING).abs() < 1e-9, "{luminance}: {shown}");
        }
        assert_eq!(disc_hold(0.0), 0.0);
        assert_eq!(disc_hold(HOLD_FROM), 0.0);
        assert_eq!(disc_hold(HOLD_FULL), 1.0);
        let middle = disc_hold((HOLD_FROM + HOLD_FULL) / 2.0);
        assert!((middle - 0.5).abs() < 1e-9, "{middle}");
    }

    #[test]
    fn exposure_spans_day_and_night() {
        let day = 1.0 - (-exposure(5000.0) * 5000.0f64).exp();
        let night = 1.0 - (-exposure(1.7e-4) * 1.7e-4f64).exp();
        assert!((0.5..0.7).contains(&day), "{day}");
        assert!((0.001..0.003).contains(&night), "{night}");
    }

    #[test]
    fn the_sky_limits_what_is_seen() {
        use sky_core::sky_quality::SkyQuality;
        // A dark sky leaves a wide field's own limit alone, and zooming in
        // still goes deeper; a twilight sky sets the limit.
        assert_eq!(visible_limit(5.8, NIGHT_SKY_ZENITH, 0.0), 5.8);
        assert!((visible_limit(9.0, NIGHT_SKY_ZENITH, 0.0) - 9.0).abs() < 1e-9);
        let dusk = visible_limit(5.8, 0.05, 0.0);
        assert!((1.5..2.5).contains(&dusk), "{dusk}");
        assert!(visible_limit(5.8, 5000.0, 0.0) < -8.0);
        // Older eyes see less against the same sky; light pollution does
        // what twilight does.
        assert!((visible_limit(5.8, 0.05, -0.4) - (dusk - 0.4)).abs() < 1e-9);
        let city = SkyQuality::from_bortle(8).zenith;
        assert!(visible_limit(5.8, city, 0.0) < 4.5);
    }

    /// Looking at the Moon through a narrow field, the eye adapts to it:
    /// its lit side is shown in the middle of the range, not as white glare.
    /// Looking away, the eye is dark-adapted again.
    #[test]
    fn a_moon_that_fills_the_view_sets_the_exposure() {
        use crate::camera::Camera;
        use crate::scene::Toggles;
        use sky_catalog::{SkyData, StarCatalog};
        use sky_core::frames::altaz_from_enu;
        use sky_core::sky_quality::SkyQuality;
        use sky_core::{Observer, SkyFrame};
        let spk = sky_ephem::Spk::parse(include_bytes!("../../../tests/golden/de440_excerpt.bsp")).unwrap();
        let data = SkyData {
            catalog: StarCatalog { epoch: 2000.0, source: String::new(), stars: Vec::new() },
            names: Default::default(),
            constellations: Vec::new(),
            boundaries: None,
            designations: Default::default(),
            deep_sky: Vec::new(),
            earth: Default::default(),
            warnings: Vec::new(),
        };
        // Greenwich, 2026-12-09 21:00 UTC: a thin crescent.
        let frame = SkyFrame::new(2_461_383.875, &Observer::from_degrees(51.4769, 0.0), &data.earth, None, Some(&spk));
        let bodies = sky_ephem::solar_system(&frame, &spk);
        let moon = bodies.iter().find(|v| v.body() == Body::Moon).unwrap();
        let (alt, az) = altaz_from_enu(moon.observed);
        let toggles = Toggles {
            stars: true,
            deep_sky: true,
            milky_way: true,
            photos: true,
            planets: true,
            sun_and_moon: true,
            star_names: true,
            constellation_names: true,
            planet_names: true,
            deep_sky_names: true,
            compass: true,
            ground: false,
            altaz_grid: false,
            equatorial_grid: false,
            figures: false,
            boundaries: false,
            atmosphere: false,
        };
        let exposure_at = |camera: Camera| {
            let scene = Scene {
                data: &data,
                frame: &frame,
                bodies: &bodies,
                moons: &[],
                camera: &camera,
                toggles,
                star_brightness: 1.0,
                star_saturation: 0.6,
                selected: None,
                sky_quality: SkyQuality::NATURAL,
                name_depth: 0.0,
                turn: None,
            };
            SkyLighting::new().light(&scene, 1.5).exposure
        };
        let close = exposure_at(Camera { azimuth: az, altitude: alt, fov: 0.6f64.to_radians() });
        let away = exposure_at(Camera { azimuth: az + PI, altitude: 0.5, fov: 0.6f64.to_radians() });
        let wide = exposure_at(Camera { azimuth: az, altitude: alt, fov: 60f64.to_radians() });
        assert!(close < away / 20.0, "adapted to the Moon: {close} against {away}");
        let lit = close * surface_luminance(moon);
        assert!((lit - ADAPTED_SHOWING).abs() < 1e-6, "its lit side is not glare: {lit}");
        assert!(wide > close * 20.0, "a small Moon in a wide view barely changes it: {wide} against {close}");
    }

    #[test]
    fn a_body_on_the_horizon_is_still_seen() {
        let s = SkyLighting::new();
        let t = s.transmittance_seen(GROUND_KM + 0.01, -0.01);
        assert!(t[0] > 0.0 && t[0] > t[2], "reddened, not black: {t:?}");
    }
}
