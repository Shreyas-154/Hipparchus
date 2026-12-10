// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atmospheric refraction: the air bends light down toward the ground, so
//! everything in the sky appears higher than it is, by about a minute of
//! arc at 45° altitude and more than half a degree at the horizon.
//!
//! Two models, each in terms of the *observed* altitude h:
//!
//! - Above 15°, `A tan z + B tan³ z` with z = 90° − h. A and B come from
//!   the refractivity of the air at the observer (Edlén's dispersion
//!   formula in the form of Birch and Downs, 1994, for 0.55 µm, scaled to
//!   the pressure and temperature) and the ratio of the atmosphere's scale
//!   height to the Earth's radius, following R. M. Green, *Spherical
//!   Astronomy*. This agrees with ERFA's `refco` to 0.02″ in A.
//! - Below 5°, where the series fails, G. G. Bennett's formula (Journal of
//!   Navigation, 1982), scaled the same way. It is good to about 0.1′ for
//!   standard air; near the horizon, real refraction changes with the
//!   weather by more than that.
//!
//! Between 5° and 15° the two are blended smoothly. Below the horizon,
//! Bennett's formula peaks at −1.7° (57′); from there the refraction fades
//! out over twenty degrees, so the sky stays smooth when the ground is
//! hidden. Every join is smooth, which keeps Newton's method quadratic.
//!
//! Refraction from a true altitude is found by Newton's method on the
//! observed-altitude model, so the two directions are exact inverses.

use crate::earth::ARCSEC;
use crate::math::Vec3;

const ARCMIN: f64 = 60.0 * ARCSEC;
/// Scale height of an isothermal atmosphere per kelvin, R / (M g), metres.
const SCALE_HEIGHT_PER_K: f64 = 8.314_462_618 / (0.028_964_4 * 9.806_65);
/// Mean radius of the Earth, metres.
const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// Wavelength the refractivity is evaluated at, micrometres (visual).
const WAVELENGTH_UM: f64 = 0.55;
/// Below this observed altitude only Bennett's formula is used; above
/// `BLEND_TO`, only the tan z series. Degrees.
const BLEND_FROM: f64 = 5.0;
const BLEND_TO: f64 = 15.0;
/// Where Bennett's formula peaks, degrees: h + 7.31 / (h + 4.4) is least
/// at h = √7.31 − 4.4, so the slope there is zero.
const BENNETT_PEAK: f64 = 2.703_701_166_919_155 - 4.4;
/// Width of the fade below the peak, degrees: wide, so the sky below the
/// horizon (seen with the ground hidden) is not visibly kinked.
const FADE: f64 = 20.0;
/// Newton steps from true to observed altitude. Three keep the round trip
/// within 10⁻⁵″ everywhere (a test checks this); two do not, just below
/// the horizon, where the first guess is furthest off.
const NEWTON_STEPS: usize = 3;
/// Step for the numerical derivative in Newton's method, radians.
const DERIVATIVE_STEP: f64 = 1e-4;

/// The air at the observer, as far as refraction cares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    pub pressure_hpa: f64,
    pub temperature_c: f64,
}

impl Atmosphere {
    /// A typical night at 10 °C, with the pressure of an isothermal
    /// atmosphere at `height_m` above sea level.
    pub fn standard(height_m: f64) -> Self {
        let temperature_c = 10.0;
        let scale_height = SCALE_HEIGHT_PER_K * (273.15 + temperature_c);
        Self { pressure_hpa: 1013.25 * (-height_m / scale_height).exp(), temperature_c }
    }
}

/// Refraction for one atmosphere. The fields are what the shaders need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refraction {
    /// Coefficients of `tan z` and `tan³ z`, radians.
    pub a: f64,
    pub b: f64,
    /// Bennett's formula's scale: the air's density relative to the
    /// 1010 hPa and 10 °C it was made for.
    pub low: f64,
}

impl Refraction {
    /// No air: directions pass through unchanged.
    pub const NONE: Self = Self { a: 0.0, b: 0.0, low: 0.0 };

    pub fn new(air: &Atmosphere) -> Self {
        let t_k = 273.15 + air.temperature_c;
        if !(air.pressure_hpa > 0.0 && air.pressure_hpa.is_finite() && t_k > 150.0 && t_k.is_finite()) {
            return Self::NONE;
        }
        // Refractivity n − 1 of standard air (15 °C, 1013.25 hPa) at the
        // wavelength, then scaled by density as an ideal gas.
        let s2 = 1.0 / (WAVELENGTH_UM * WAVELENGTH_UM);
        let standard = (8342.54 + 2_406_147.0 / (130.0 - s2) + 15_998.0 / (38.9 - s2)) * 1e-8;
        let gamma = standard * (air.pressure_hpa / 1013.25) * (288.15 / t_k);
        let beta = SCALE_HEIGHT_PER_K * t_k / EARTH_RADIUS_M;
        Self {
            a: gamma * (1.0 - beta),
            b: -gamma * (beta - gamma / 2.0),
            low: (air.pressure_hpa / 1010.0) * (283.15 / t_k),
        }
    }

    pub fn is_none(&self) -> bool {
        self.a == 0.0 && self.b == 0.0 && self.low == 0.0
    }

    /// Refraction in radians of something seen at observed altitude `h`
    /// (radians): its true altitude is `h` minus this.
    pub fn at_observed(&self, h: f64) -> f64 {
        let deg = h.to_degrees();
        // Bennett: R = cot(h + 7.31 / (h + 4.4)) arcminutes, h in degrees.
        let held = deg.max(BENNETT_PEAK);
        let fade = smoothstep(BENNETT_PEAK - FADE, BENNETT_PEAK, deg);
        let low = self.low * ARCMIN / (held + 7.31 / (held + 4.4)).to_radians().tan() * fade;
        let tan_z = 1.0 / deg.max(BLEND_FROM).to_radians().tan();
        let high = (self.a + self.b * tan_z * tan_z) * tan_z;
        low + (high - low) * smoothstep(BLEND_FROM, BLEND_TO, deg)
    }

    /// Observed altitude of something at true altitude `h`, radians.
    pub fn observed_altitude(&self, h: f64) -> f64 {
        if self.is_none() {
            return h;
        }
        // Solve o − R(o) = h. The slope of R stays well under 1 in size, so
        // Newton's method converges from any start.
        let mut o = h + self.at_observed(h);
        for _ in 0..NEWTON_STEPS {
            let f = o - self.at_observed(o) - h;
            let slope = (self.at_observed(o + DERIVATIVE_STEP) - self.at_observed(o - DERIVATIVE_STEP))
                / (2.0 * DERIVATIVE_STEP);
            o -= f / (1.0 - slope);
        }
        o
    }

    /// True altitude of something seen at observed altitude `o`, radians.
    pub fn true_altitude(&self, o: f64) -> f64 {
        o - self.at_observed(o)
    }

    /// True local direction (east-north-up) to observed.
    pub fn refract(&self, enu: Vec3) -> Vec3 {
        self.with_altitude(enu, |h| self.observed_altitude(h))
    }

    /// Observed local direction to true.
    pub fn unrefract(&self, enu: Vec3) -> Vec3 {
        self.with_altitude(enu, |o| self.true_altitude(o))
    }

    /// Moves a unit vector to a new altitude at the same azimuth.
    fn with_altitude(&self, enu: Vec3, f: impl Fn(f64) -> f64) -> Vec3 {
        let horizontal = enu.x.hypot(enu.y);
        if self.is_none() || horizontal < 1e-12 {
            return enu; // the zenith has no refraction (and no azimuth)
        }
        let (s, c) = f(enu.z.atan2(horizontal)).sin_cos();
        Vec3::new(enu.x / horizontal * c, enu.y / horizontal * c, s)
    }
}

/// Hermite step from 0 at `a` to 1 at `b`, as in WGSL.
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standard() -> Refraction {
        Refraction::new(&Atmosphere { pressure_hpa: 1010.0, temperature_c: 10.0 })
    }

    #[test]
    fn familiar_values() {
        let r = standard();
        let at = |deg: f64| r.at_observed(deg.to_radians()) / ARCSEC;
        // About 34′ at the horizon, 58″ at 45° and nothing at the zenith.
        assert!((at(0.0) / 60.0 - 34.5).abs() < 0.5, "{}", at(0.0) / 60.0);
        assert!((at(45.0) - 58.1).abs() < 0.3, "{}", at(45.0));
        assert!(at(90.0).abs() < 1e-6);
        // A = 58.2″ for standard air, and B a small negative correction.
        assert!((r.a / ARCSEC - 58.1).abs() < 0.2, "{}", r.a / ARCSEC);
        assert!(r.b < 0.0 && r.b / ARCSEC > -0.1);
    }

    #[test]
    fn falls_steadily_from_the_horizon_up() {
        let r = standard();
        let mut last = f64::INFINITY;
        for tenth in -16..=900 {
            let now = r.at_observed((f64::from(tenth) / 10.0).to_radians());
            assert!(now < last, "not decreasing at {}°", f64::from(tenth) / 10.0);
            last = now;
        }
    }

    #[test]
    fn observed_and_true_are_inverses() {
        let r = standard();
        let mut worst: f64 = 0.0;
        for tenth in -900..=900 {
            let h = (f64::from(tenth) / 10.0).to_radians();
            let o = r.observed_altitude(h);
            worst = worst.max((r.true_altitude(o) - h).abs());
            assert!(o >= h - 1e-12, "refraction never lowers");
        }
        assert!(worst / ARCSEC < 1e-5, "worst {}″", worst / ARCSEC);
    }

    #[test]
    fn the_mapping_never_folds() {
        // Each observed altitude comes from exactly one true altitude.
        let r = standard();
        let mut last = f64::NEG_INFINITY;
        for hundredth in -9000..=9000 {
            let o = f64::from(hundredth) / 100.0;
            let h = r.true_altitude(o.to_radians());
            assert!(h > last, "folds at {o}°");
            last = h;
        }
    }

    #[test]
    fn thinner_colder_air() {
        // High and cold, less air: less refraction. Warm: less too.
        let base = standard().at_observed(0.5);
        let high = Refraction::new(&Atmosphere::standard(4200.0)).at_observed(0.5);
        let warm = Refraction::new(&Atmosphere { pressure_hpa: 1010.0, temperature_c: 35.0 }).at_observed(0.5);
        assert!(high < 0.65 * base && high > 0.55 * base, "{}", high / base);
        assert!(warm < base);
        let p = Atmosphere::standard(4200.0).pressure_hpa;
        assert!((600.0..625.0).contains(&p), "{p}");
    }

    #[test]
    fn directions_keep_their_azimuth() {
        let r = standard();
        let enu = Vec3::new(0.6, -0.3, 0.05).normalize();
        let seen = r.refract(enu);
        assert!((seen.length() - 1.0).abs() < 1e-15);
        assert!((seen.x.atan2(seen.y) - enu.x.atan2(enu.y)).abs() < 1e-15);
        assert!(seen.z > enu.z);
        assert!(r.unrefract(seen).angle_to(enu) < 1e-3 * ARCSEC);
        // The zenith stays put; no air changes nothing.
        let up = Vec3::new(0.0, 0.0, 1.0);
        assert_eq!(r.refract(up), up);
        assert_eq!(Refraction::NONE.refract(enu), enu);
    }

    #[test]
    fn nonsense_air_means_no_refraction() {
        for (p, t) in [(0.0, 10.0), (-5.0, 10.0), (f64::NAN, 10.0), (1010.0, -300.0), (1010.0, f64::INFINITY)] {
            assert!(Refraction::new(&Atmosphere { pressure_hpa: p, temperature_c: t }).is_none());
        }
    }
}
