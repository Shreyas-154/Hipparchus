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
    0.044 * adaptation.max(1e-7).powf(-0.646)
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

    pub fn light(&self, scene: &Scene) -> SkyLight {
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
        let adaptation = artificial * night_glow(elevation)
            + if scene.toggles.atmosphere {
                luminance(self.scattering.background(radius_km, toward, &lights))
            } else {
                night_sky(elevation)
            };
        SkyLight { sun, moon, radius_km, exposure: exposure(adaptation), ground: GROUND_REFLECTANCE / PI * illuminance }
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
            entries: &[texture_entry(0), texture_entry(1), sampler_entry(2), sampler_entry(3)],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&sky_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&transmittance) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&around) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&clamp) },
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
        let city = SkyQuality::from_bortle(8, None).zenith;
        assert!(visible_limit(5.8, city, 0.0) < 4.5);
    }

    #[test]
    fn a_body_on_the_horizon_is_still_seen() {
        let s = SkyLighting::new();
        let t = s.transmittance_seen(GROUND_KM + 0.01, -0.01);
        assert!(t[0] > 0.0 && t[0] > t[2], "reddened, not black: {t:?}");
    }
}
