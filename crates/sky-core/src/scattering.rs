// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Light scattered by the air: the blue day sky, sunsets, twilight and
//! the moonlit night.
//!
//! A spherical atmosphere of air molecules (Rayleigh scattering), aerosols
//! (Mie scattering) and ozone (absorption), with the parameters of
//! E. Bruneton's "Precomputed Atmospheric Scattering" (2008, revised
//! 2017). Light scattered once is integrated along each line of sight;
//! light scattered many times is added with the approximation of
//! S. Hillaire, "A Scalable and Production Ready Sky and Atmosphere
//! Rendering Technique" (2020): the second order, with an isotropic phase,
//! summed as a geometric series. Two tables are computed once, here: the
//! transmittance from any height in any direction to space, and the
//! multiple-scattering term. The GPU receives the same tables and
//! evaluates the sky the same way every frame (shaders/air.wgsl).
//!
//! Distances are in kilometres from the Earth's centre, in the observer's
//! local frame (east, north, up), with the observer on the local vertical.
//! Light sources are given by their illuminance at the top of the
//! atmosphere in lux; sky luminance comes out in cd/m² per sRGB channel.

use crate::math::Vec3;
use std::f64::consts::PI;

/// Radius of the ground and of the top of the atmosphere, km.
pub const GROUND_KM: f64 = 6360.0;
pub const TOP_KM: f64 = 6460.0;
/// Rayleigh scattering at sea level for the sRGB primaries (680, 550 and
/// 440 nm), per km, and its scale height.
const RAYLEIGH: [f64; 3] = [5.802e-3, 13.558e-3, 33.1e-3];
const RAYLEIGH_HEIGHT: f64 = 8.0;
/// Aerosol scattering and extinction at sea level, per km, scale height,
/// and the asymmetry of its phase function.
const MIE_SCATTERING: f64 = 3.996e-3;
const MIE_EXTINCTION: f64 = 4.440e-3;
const MIE_HEIGHT: f64 = 1.2;
const MIE_G: f64 = 0.8;
/// Ozone absorption at its peak, per km, in a layer from 10 to 40 km.
const OZONE: [f64; 3] = [0.650e-3, 1.881e-3, 0.085e-3];
const OZONE_CENTRE: f64 = 25.0;
const OZONE_HALF_WIDTH: f64 = 15.0;
const GROUND_ALBEDO: f64 = 0.3;

/// Table sizes: transmittance (cosine of the zenith angle × height) and
/// multiple scattering (cosine of the Sun's zenith angle × height).
pub const TRANSMITTANCE_SIZE: (usize, usize) = (256, 64);
pub const MULTIPLE_SIZE: (usize, usize) = (32, 32);
const TRANSMITTANCE_STEPS: usize = 64;
const MULTIPLE_DIRECTIONS: usize = 64;
const MULTIPLE_STEPS: usize = 20;
/// Steps along a line of sight; must match SKY_STEPS in air.wgsl.
pub const SKY_STEPS: usize = 32;

/// Sunlight above the atmosphere in sRGB, scaled to unit luminance: a
/// shade warmer than the D65 white point.
pub const SUNLIGHT: [f64; 3] = [1.018, 0.998, 0.967];
/// Relative luminance of linear sRGB.
pub const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// The moonless natural night sky at the zenith, cd/m²: airglow, faint
/// stars and zodiacal light, about 22 magnitudes per square arcsecond.
pub const NIGHT_SKY_ZENITH: f64 = 1.7e-4;
/// The illuminance it gives on the ground, lux.
pub const NIGHT_SKY_ILLUMINANCE: f64 = 0.0015;

pub type Rgb = [f64; 3];

pub fn luminance(c: Rgb) -> f64 {
    c[0] * LUMA[0] + c[1] * LUMA[1] + c[2] * LUMA[2]
}

/// Illuminance in lux of a body of visual magnitude `m` (2.54 µlx at
/// magnitude zero): 126,000 lux for the Sun, 0.3 lux for the full Moon.
pub fn illuminance_of_magnitude(m: f64) -> f64 {
    2.54e-6 * 10f64.powf(-0.4 * m)
}

/// The natural night sky at elevation `elevation` (radians), cd/m²: it
/// brightens toward the horizon, about threefold, because the glowing
/// layer high up is seen through a longer path there.
pub fn night_sky(elevation: f64) -> f64 {
    NIGHT_SKY_ZENITH * night_glow(elevation)
}

/// How much brighter the night sky is at `elevation` than at the zenith:
/// 1 overhead, 3 at the horizon. Used for light pollution too.
pub fn night_glow(elevation: f64) -> f64 {
    let s = 1.0 - elevation.clamp(0.0, PI / 2.0).sin();
    1.0 + 2.0 * s * s * s
}

/// Naked-eye limiting magnitude against a background of `luminance`
/// cd/m², with the relation of B. E. Schaefer (1990) as used for sky
/// quality meters: 6.6 under a dark sky, about 4 in a suburb, and nothing
/// fainter than −9 in daylight.
pub fn naked_eye_limit(luminance: f64) -> f64 {
    let b = 12.58 - 2.5 * luminance.max(1e-9).log10(); // magnitudes per square arcsecond
    7.93 - 5.0 * (10f64.powf(4.316 - b / 5.0) + 1.0).log10()
}

/// A source of light for the sky: the Sun or the Moon.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    /// Unit vector toward it, in the local frame.
    pub direction: Vec3,
    /// Illuminance above the atmosphere, lux.
    pub illuminance: f64,
}

/// A table of RGB values, sampled with bilinear interpolation between
/// texel centres, as a GPU texture is.
#[derive(Clone, Debug)]
pub struct Table {
    pub width: usize,
    pub height: usize,
    /// Row-major, `height` rows of `width` texels.
    pub texels: Vec<[f32; 3]>,
}

impl Table {
    fn sample(&self, u: f64, v: f64) -> Rgb {
        let x = (u * self.width as f64 - 0.5).clamp(0.0, (self.width - 1) as f64);
        let y = (v * self.height as f64 - 0.5).clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let at = |x: usize, y: usize| self.texels[y * self.width + x];
        let mut out = [0.0; 3];
        for (c, o) in out.iter_mut().enumerate() {
            let top = f64::from(at(x0, y0)[c]) * (1.0 - fx) + f64::from(at(x1, y0)[c]) * fx;
            let bottom = f64::from(at(x0, y1)[c]) * (1.0 - fx) + f64::from(at(x1, y1)[c]) * fx;
            *o = top * (1.0 - fy) + bottom * fy;
        }
        out
    }
}

// --- the air ----------------------------------------------------------

/// Extinction (scattering plus absorption) per km at height `h` km.
fn extinction(h: f64) -> Rgb {
    let (r, m, o) = densities(h);
    std::array::from_fn(|c| RAYLEIGH[c] * r + MIE_EXTINCTION * m + OZONE[c] * o)
}

/// Rayleigh scattering (per channel) and Mie scattering, per km.
fn scattering(h: f64) -> (Rgb, f64) {
    let (r, m, _) = densities(h);
    (RAYLEIGH.map(|k| k * r), MIE_SCATTERING * m)
}

/// Relative densities of air, aerosols and ozone.
fn densities(h: f64) -> (f64, f64, f64) {
    let h = h.max(0.0);
    (
        (-h / RAYLEIGH_HEIGHT).exp(),
        (-h / MIE_HEIGHT).exp(),
        (1.0 - (h - OZONE_CENTRE).abs() / OZONE_HALF_WIDTH).max(0.0),
    )
}

fn rayleigh_phase(cos: f64) -> f64 {
    3.0 / (16.0 * PI) * (1.0 + cos * cos)
}

/// Cornette-Shanks phase function for aerosols.
fn mie_phase(cos: f64) -> f64 {
    let g2 = MIE_G * MIE_G;
    3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + cos * cos)
        / ((2.0 + g2) * (1.0 + g2 - 2.0 * MIE_G * cos).max(1e-9).powf(1.5))
}

// --- geometry -----------------------------------------------------------

/// Distance from radius `r` along a direction whose cosine with the
/// vertical is `mu`, to the top of the atmosphere.
fn distance_to_top(r: f64, mu: f64) -> f64 {
    -r * mu + (r * r * (mu * mu - 1.0) + TOP_KM * TOP_KM).max(0.0).sqrt()
}

fn distance_to_ground(r: f64, mu: f64) -> f64 {
    -r * mu - (r * r * (mu * mu - 1.0) + GROUND_KM * GROUND_KM).max(0.0).sqrt()
}

fn hits_ground(r: f64, mu: f64) -> bool {
    mu < 0.0 && r * r * (mu * mu - 1.0) + GROUND_KM * GROUND_KM >= 0.0
}

/// Keeps a radius inside the atmosphere.
pub fn clamp_radius(r: f64) -> f64 {
    r.clamp(GROUND_KM + 1e-3, TOP_KM - 1e-3)
}

/// Texture coordinate of `x` in [0, 1] such that 0 and 1 fall on the
/// centres of the first and last texels.
fn to_texel(x: f64, size: usize) -> f64 {
    0.5 / size as f64 + x * (1.0 - 1.0 / size as f64)
}

fn from_texel(u: f64, size: usize) -> f64 {
    (u - 0.5 / size as f64) / (1.0 - 1.0 / size as f64)
}

/// The transmittance table's coordinates, after Bruneton (2017): the
/// distance to the top, relative to its range at that height, and the
/// height as the distance to the horizon. This puts texels where the
/// transmittance changes fastest, near the horizon.
fn transmittance_uv(r: f64, mu: f64) -> (f64, f64) {
    let big_h = (TOP_KM * TOP_KM - GROUND_KM * GROUND_KM).sqrt();
    let rho = (r * r - GROUND_KM * GROUND_KM).max(0.0).sqrt();
    let d = distance_to_top(r, mu);
    let (d_min, d_max) = (TOP_KM - r, rho + big_h);
    let x_mu = (d - d_min) / (d_max - d_min);
    (to_texel(x_mu, TRANSMITTANCE_SIZE.0), to_texel(rho / big_h, TRANSMITTANCE_SIZE.1))
}

fn transmittance_params(u: f64, v: f64) -> (f64, f64) {
    let big_h = (TOP_KM * TOP_KM - GROUND_KM * GROUND_KM).sqrt();
    let rho = big_h * from_texel(v, TRANSMITTANCE_SIZE.1);
    let r = (rho * rho + GROUND_KM * GROUND_KM).sqrt();
    let (d_min, d_max) = (TOP_KM - r, rho + big_h);
    let d = d_min + from_texel(u, TRANSMITTANCE_SIZE.0) * (d_max - d_min);
    let mu = if d == 0.0 { 1.0 } else { ((big_h * big_h - rho * rho - d * d) / (2.0 * r * d)).clamp(-1.0, 1.0) };
    (r, mu)
}

fn multiple_uv(r: f64, mu_s: f64) -> (f64, f64) {
    (
        to_texel(mu_s * 0.5 + 0.5, MULTIPLE_SIZE.0),
        to_texel(((r - GROUND_KM) / (TOP_KM - GROUND_KM)).clamp(0.0, 1.0), MULTIPLE_SIZE.1),
    )
}

/// Evenly spread unit vectors (a Fibonacci sphere).
fn sphere_directions(n: usize) -> impl Iterator<Item = Vec3> {
    let golden = PI * (3.0 - 5f64.sqrt());
    (0..n).map(move |j| {
        let z = 1.0 - (2.0 * j as f64 + 1.0) / n as f64;
        let rho = (1.0 - z * z).sqrt();
        let phi = golden * j as f64;
        Vec3::new(rho * phi.cos(), rho * phi.sin(), z)
    })
}

/// exp(−x) per channel, and the integral of exp(−σ t) over a step,
/// divided by the step (so a thin step gives 1).
fn step_factors(sigma: Rgb, dt: f64) -> (Rgb, Rgb) {
    let t = sigma.map(|s| (-s * dt).exp());
    let integral = std::array::from_fn(|c| if sigma[c] > 1e-12 { (1.0 - t[c]) / sigma[c] } else { dt });
    (t, integral)
}

// --- the model -------------------------------------------------------------

/// The two precomputed tables, and the sky evaluated from them.
#[derive(Clone, Debug)]
pub struct Scattering {
    pub transmittance: Table,
    pub multiple: Table,
}

impl Default for Scattering {
    fn default() -> Self {
        Self::new()
    }
}

impl Scattering {
    pub fn new() -> Self {
        let mut s = Self {
            transmittance: Table { width: 1, height: 1, texels: vec![[1.0; 3]] },
            multiple: Table { width: 1, height: 1, texels: vec![[0.0; 3]] },
        };
        s.transmittance = transmittance_table();
        s.multiple = s.multiple_table();
        s
    }

    /// Fraction of light that crosses the atmosphere from radius `r` to
    /// space in a direction with cosine `mu` to the vertical; zero if the
    /// ground is in the way.
    pub fn transmittance_to_space(&self, r: f64, mu: f64) -> Rgb {
        if hits_ground(r, mu) {
            return [0.0; 3];
        }
        let (u, v) = transmittance_uv(r, mu);
        self.transmittance.sample(u, v)
    }

    fn multiple_at(&self, r: f64, mu_s: f64) -> Rgb {
        let (u, v) = multiple_uv(r, mu_s);
        self.multiple.sample(u, v)
    }

    /// Light scattered toward the observer from direction `view` (a unit
    /// vector in the local frame) by an observer at radius `r` km, in
    /// cd/m² per channel. The natural night sky is not included.
    pub fn sky(&self, r: f64, view: Vec3, lights: &[Light]) -> Rgb {
        self.sky_with_steps(r, view, lights, SKY_STEPS)
    }

    fn sky_with_steps(&self, r: f64, view: Vec3, lights: &[Light], steps: usize) -> Rgb {
        let r = clamp_radius(r);
        let origin = Vec3::new(0.0, 0.0, r);
        let mu = view.z;
        let length = if hits_ground(r, mu) { distance_to_ground(r, mu) } else { distance_to_top(r, mu) };
        let mut through = [1.0; 3];
        let mut out = [0.0; 3];
        for i in 0..steps {
            // Steps grow with distance: the air is densest near the observer.
            let (a, b) = (i as f64 / steps as f64, (i + 1) as f64 / steps as f64);
            let (t0, t1) = (length * a * a, length * b * b);
            let p = origin + view * ((t0 + t1) / 2.0);
            let rp = p.length();
            let h = rp - GROUND_KM;
            let (sigma_r, sigma_m) = scattering(h);
            let (step_t, integral) = step_factors(extinction(h), t1 - t0);
            for light in lights {
                let mu_s = p.dot(light.direction) / rp;
                let sun = self.transmittance_to_space(rp, mu_s);
                let ms = self.multiple_at(rp, mu_s);
                let cos = view.dot(light.direction);
                let (pr, pm) = (rayleigh_phase(cos), mie_phase(cos));
                for c in 0..3 {
                    let source = sigma_r[c] * (pr * sun[c] + ms[c]) + sigma_m * (pm * sun[c] + ms[c]);
                    out[c] += light.illuminance * SUNLIGHT[c] * through[c] * source * integral[c];
                }
            }
            for c in 0..3 {
                through[c] *= step_t[c];
            }
        }
        out
    }

    /// Everything the observer sees in a direction above the horizon:
    /// scattered light plus the natural night sky, cd/m².
    pub fn background(&self, r: f64, view: Vec3, lights: &[Light]) -> Rgb {
        let night = night_sky(view.z.clamp(-1.0, 1.0).asin());
        self.sky(r, view, lights).map(|x| x + night)
    }

    /// Illuminance on level ground at radius `r`, lux: the lights direct,
    /// the sky, and the natural night sky.
    pub fn illuminance(&self, r: f64, lights: &[Light]) -> f64 {
        let r = clamp_radius(r);
        let mut lux = NIGHT_SKY_ILLUMINANCE;
        for light in lights {
            let mu = light.direction.z;
            if mu > 0.0 {
                let t = self.transmittance_to_space(r, mu);
                lux += light.illuminance * mu * luminance(std::array::from_fn(|c| SUNLIGHT[c] * t[c]));
            }
        }
        // The sky, over the upper hemisphere, weighted by the cosine.
        let (rings, sectors) = (6, 12);
        let (d_theta, d_phi) = (PI / 2.0 / rings as f64, 2.0 * PI / sectors as f64);
        for i in 0..rings {
            let theta = (i as f64 + 0.5) * d_theta;
            for j in 0..sectors {
                let phi = (j as f64 + 0.5) * d_phi;
                let view = Vec3::new(theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos());
                let l = luminance(self.sky_with_steps(r, view, lights, 24));
                lux += l * theta.cos() * theta.sin() * d_theta * d_phi;
            }
        }
        lux
    }

    /// Light scattered two or more times, per unit illuminance, at radius
    /// `r` with the Sun at cosine `mu_s` to the vertical (Hillaire 2020).
    fn multiple_table(&self) -> Table {
        let (w, h) = MULTIPLE_SIZE;
        let directions: Vec<Vec3> = sphere_directions(MULTIPLE_DIRECTIONS).collect();
        let mut texels = Vec::with_capacity(w * h);
        for y in 0..h {
            let r = clamp_radius(GROUND_KM + from_texel((y as f64 + 0.5) / h as f64, h) * (TOP_KM - GROUND_KM));
            for x in 0..w {
                let mu_s = (from_texel((x as f64 + 0.5) / w as f64, w) * 2.0 - 1.0).clamp(-1.0, 1.0);
                let sun = Vec3::new((1.0 - mu_s * mu_s).max(0.0).sqrt(), 0.0, mu_s);
                let origin = Vec3::new(0.0, 0.0, r);
                let (mut second, mut transfer) = ([0.0; 3], [0.0; 3]);
                for dir in &directions {
                    let ground = hits_ground(r, dir.z);
                    let length = if ground { distance_to_ground(r, dir.z) } else { distance_to_top(r, dir.z) };
                    let dt = length / MULTIPLE_STEPS as f64;
                    let mut through = [1.0; 3];
                    for i in 0..MULTIPLE_STEPS {
                        let p = origin + *dir * ((i as f64 + 0.5) * dt);
                        let rp = p.length();
                        let hh = rp - GROUND_KM;
                        let (sigma_r, sigma_m) = scattering(hh);
                        let (step_t, integral) = step_factors(extinction(hh), dt);
                        let lit = self.transmittance_to_space(rp, p.dot(sun) / rp);
                        for c in 0..3 {
                            let sigma_s = sigma_r[c] + sigma_m;
                            // Sunlight scattered once with an isotropic phase,
                            // and unit light scattered once (the transfer).
                            second[c] += through[c] * sigma_s * lit[c] / (4.0 * PI) * integral[c];
                            transfer[c] += through[c] * sigma_s * integral[c];
                            through[c] *= step_t[c];
                        }
                    }
                    if ground {
                        // Sunlight reflected by the ground below.
                        let n = (origin + *dir * length).normalize();
                        let cos = n.dot(sun);
                        if cos > 0.0 {
                            let lit = self.transmittance_to_space(GROUND_KM, cos);
                            for c in 0..3 {
                                second[c] += through[c] * lit[c] * cos * GROUND_ALBEDO / PI;
                            }
                        }
                    }
                }
                let n = MULTIPLE_DIRECTIONS as f64;
                texels.push(std::array::from_fn(|c| {
                    let (l2, f) = (second[c] / n, transfer[c] / n);
                    (l2 / (1.0 - f).max(1e-3)) as f32
                }));
            }
        }
        Table { width: w, height: h, texels }
    }
}

fn transmittance_table() -> Table {
    let (w, h) = TRANSMITTANCE_SIZE;
    let mut texels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (r, mu) = transmittance_params((x as f64 + 0.5) / w as f64, (y as f64 + 0.5) / h as f64);
            let length = distance_to_top(r, mu);
            let dt = length / TRANSMITTANCE_STEPS as f64;
            let mut depth = [0.0; 3];
            for i in 0..TRANSMITTANCE_STEPS {
                let t = (i as f64 + 0.5) * dt;
                let rp = (r * r + t * t + 2.0 * r * mu * t).sqrt();
                let e = extinction(rp - GROUND_KM);
                for c in 0..3 {
                    depth[c] += e[c] * dt;
                }
            }
            texels.push(depth.map(|d| (-d).exp() as f32));
        }
    }
    Table { width: w, height: h, texels }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn model() -> &'static Scattering {
        static MODEL: OnceLock<Scattering> = OnceLock::new();
        MODEL.get_or_init(Scattering::new)
    }

    fn sun_at(altitude_deg: f64) -> Light {
        let a = altitude_deg.to_radians();
        Light { direction: Vec3::new(0.0, a.cos(), a.sin()), illuminance: illuminance_of_magnitude(-26.74) }
    }

    #[test]
    fn table_coordinates_round_trip() {
        for (r, mu) in [(GROUND_KM + 0.01, 0.0), (6365.0, 0.3), (6400.0, -0.1), (6450.0, 0.99)] {
            let (u, v) = transmittance_uv(r, mu);
            let (r2, mu2) = transmittance_params(u, v);
            assert!((r - r2).abs() < 1e-6 && (mu - mu2).abs() < 1e-9, "{r} {mu} -> {r2} {mu2}");
        }
    }

    #[test]
    fn straight_up_matches_the_column_of_air() {
        // Optical depth to space straight up: each component's density
        // times its scale height (ozone: its layer, 15 km of peak density).
        let t = model().transmittance_to_space(GROUND_KM, 1.0);
        for c in 0..3 {
            let depth = RAYLEIGH[c] * RAYLEIGH_HEIGHT * (1.0 - (-100.0 / RAYLEIGH_HEIGHT).exp())
                + MIE_EXTINCTION * MIE_HEIGHT
                + OZONE[c] * OZONE_HALF_WIDTH;
            assert!((t[c] - (-depth).exp()).abs() < 2e-3, "channel {c}: {} vs {}", t[c], (-depth).exp());
        }
        // Blue light is lost more than red; nothing reaches through the ground.
        assert!(t[2] < t[1] && t[1] < t[0]);
        assert_eq!(model().transmittance_to_space(GROUND_KM + 1.0, -0.5), [0.0; 3]);
    }

    #[test]
    fn noon_sky_is_blue_and_sunset_red() {
        let m = model();
        let up = Vec3::new(0.0, 0.0, 1.0);
        let noon = m.sky(GROUND_KM, up, &[sun_at(60.0)]);
        assert!(noon[2] > noon[1] && noon[1] > noon[0], "{noon:?}");
        let zenith = luminance(noon);
        eprintln!("noon zenith {zenith:.0} cd/m², rgb {noon:.0?}");
        assert!((1000.0..12_000.0).contains(&zenith), "zenith at noon {zenith} cd/m²");
        // Toward the setting Sun, low down: red beats blue.
        let low = Vec3::new(0.0, 2f64.to_radians().cos(), 2f64.to_radians().sin());
        let sunset = m.sky(GROUND_KM, low, &[sun_at(0.5)]);
        assert!(sunset[0] > sunset[2], "{sunset:?}");
    }

    #[test]
    fn twilight_darkens_steadily() {
        let m = model();
        let up = Vec3::new(0.0, 0.0, 1.0);
        let mut last = f64::INFINITY;
        for alt in [10.0, 0.0, -3.0, -6.0, -9.0, -12.0, -15.0, -18.0] {
            let l = luminance(m.background(GROUND_KM, up, &[sun_at(alt)]));
            assert!(l < last, "not darker at {alt}°: {l}");
            last = l;
        }
        // By astronomical twilight's end the sky is the night sky.
        assert!(last < 2.0 * NIGHT_SKY_ZENITH, "{last}");
    }

    #[test]
    fn illuminance_follows_the_standard_twilight_curve() {
        // Horizontal illuminance under a clear sky, as tabulated in the
        // Explanatory Supplement to the Astronomical Almanac. Real skies
        // vary by factors of two with haze. The model's air is clean and its
        // multiple scattering is generous once the Sun is down, so deep
        // twilight comes out bright: 2.5 times the table at −6°, nearly 4 at
        // −12° (where the zenith, at 18.3 magnitudes per square arcsecond,
        // is still within what observatories measure).
        let m = model();
        for (alt, lux, factor) in
            [(60.0, 95_000.0, 1.5), (20.0, 30_000.0, 2.0), (0.0, 700.0, 2.5), (-6.0, 3.0, 3.0), (-12.0, 0.008, 4.0)]
        {
            let e = m.illuminance(GROUND_KM, &[sun_at(alt)]);
            eprintln!("Sun at {alt:>5}°: {e:.4} lux (reference {lux})");
            assert!(e > lux / factor && e < lux * factor, "Sun at {alt}°: {e} lux, expected about {lux}");
        }
    }

    #[test]
    fn limiting_magnitude() {
        assert!((naked_eye_limit(NIGHT_SKY_ZENITH) - 6.6).abs() < 0.05);
        assert!(naked_eye_limit(5000.0) < -8.0);
        assert!((naked_eye_limit(0.01) - 3.3).abs() < 0.6, "{}", naked_eye_limit(0.01));
        assert!((illuminance_of_magnitude(-26.74) - 126_000.0).abs() < 1000.0);
    }
}
