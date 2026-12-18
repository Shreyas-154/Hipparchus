// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sizes, brightness and colours of the Sun, Moon and planets.
//!
//! Planet magnitudes follow A. Mallama and J. L. Hilton, "Computing
//! apparent planetary magnitudes for The Astronomical Almanac", Astronomy
//! and Computing 25 (2018), equations 2 to 17, without the small Mars
//! corrections for longitude and season, which the paper gives as tables.
//! The Moon uses the phase law in Allen's *Astrophysical Quantities*; the
//! Sun, V = −26.74 at 1 AU. Radii are the equatorial ones (IAU), as used by
//! JPL Horizons for angular diameters.

use sky_core::time::{DAYS_PER_JULIAN_CENTURY, DAYS_PER_JULIAN_YEAR, J2000};
use sky_core::{Body, Sighting, Vec3};

/// Equatorial radius, km.
pub fn equatorial_radius_km(body: Body) -> f64 {
    match body {
        Body::Sun => 695_700.0,
        Body::Moon => 1737.4,
        Body::Mercury => 2440.53,
        Body::Venus => 6051.8,
        Body::Earth => 6378.137,
        Body::Mars => 3396.19,
        Body::Jupiter => 71_492.0,
        Body::Saturn => 60_268.0,
        Body::Uranus => 25_559.0,
        Body::Neptune => 24_764.0,
        Body::Pluto => 1188.3,
    }
}

/// A body's colour as drawn, linear RGB with the brightest channel at 1.
pub fn tint(body: Body) -> [f32; 3] {
    match body {
        Body::Sun => [1.0, 0.96, 0.90],
        Body::Moon => [1.0, 0.97, 0.92],
        Body::Mercury => [1.0, 0.92, 0.84],
        Body::Venus => [1.0, 0.98, 0.90],
        Body::Earth => [0.6, 0.75, 1.0],
        Body::Mars => [1.0, 0.62, 0.42],
        Body::Jupiter => [1.0, 0.94, 0.84],
        Body::Saturn => [1.0, 0.91, 0.74],
        Body::Uranus => [0.78, 0.95, 1.0],
        Body::Neptune => [0.62, 0.78, 1.0],
        Body::Pluto => [1.0, 0.9, 0.78],
    }
}

/// Poles (IAU 2015 report), right ascension and declination in degrees at
/// `t` Julian centuries from J2000.
fn pole(body: Body, t: f64) -> Vec3 {
    let (ra, dec): (f64, f64) = match body {
        Body::Saturn => (40.589 - 0.036 * t, 83.537 - 0.004 * t),
        Body::Uranus => (257.311, -15.175),
        _ => (0.0, 90.0),
    };
    Vec3::from_spherical(ra.to_radians(), dec.to_radians())
}

/// Planetocentric latitude, radians, of the direction `toward` as seen from
/// a body whose pole is `pole`.
fn latitude(pole: Vec3, toward: Vec3) -> f64 {
    pole.dot(toward.normalize()).clamp(-1.0, 1.0).asin()
}

/// Visual magnitude. `with_rings` adds Saturn's rings, as the eye sees
/// them (and as Horizons now reports). The second value is
/// false when the phase angle is outside the range the formula was fitted
/// to (the magnitude is then extrapolated from its edge).
pub fn magnitude(s: &Sighting, jd_tdb: f64, with_rings: bool) -> (f64, bool) {
    let d = s.distance();
    let r = s.from_sun.length();
    let alpha = s.phase_angle().to_degrees();
    let distance_term = 5.0 * (r * d).log10();
    let poly = |c: &[f64], a: f64| c.iter().rev().fold(0.0, |acc, k| acc * a + k);
    match s.body {
        Body::Sun => (-26.74 + 5.0 * d.log10(), true),
        Body::Earth => (f64::NAN, false),
        Body::Moon => {
            let d_km = d * sky_core::astrometry::AU_KM;
            (-12.73 + 0.026 * alpha + 4e-9 * alpha.powi(4) + 5.0 * (r * d_km / 384_400.0).log10(), alpha <= 175.0)
        }
        Body::Mercury => {
            let a = alpha.clamp(0.0, 170.0);
            let c = [-0.613, 6.3280e-02, -1.6336e-03, 3.3644e-05, -3.4265e-07, 1.6893e-09, -3.0334e-12];
            (distance_term + poly(&c, a), alpha <= 170.0)
        }
        Body::Venus => {
            let v = if alpha <= 163.7 {
                poly(&[-4.384, -1.044e-03, 3.687e-04, -2.814e-06, 8.938e-09], alpha)
            } else {
                poly(&[236.058_28, -2.819_14, 8.390_34e-03], alpha.min(179.0))
            };
            (distance_term + v, alpha < 179.0)
        }
        Body::Mars => {
            let v = if alpha <= 50.0 {
                poly(&[-1.601, 0.02267, -0.0001302], alpha)
            } else {
                poly(&[-0.367, -0.02573, 0.0003445], alpha.min(120.0))
            };
            (distance_term + v, alpha <= 120.0)
        }
        Body::Jupiter => {
            let v = if alpha <= 12.0 {
                poly(&[-9.395, -3.7e-04, 6.16e-04], alpha)
            } else {
                let x = alpha.min(130.0) / 180.0;
                -9.428 - 2.5 * poly(&[1.0, -1.507, -0.363, -0.062, 2.809, -1.876], x).log10()
            };
            (distance_term + v, alpha <= 130.0)
        }
        Body::Saturn => {
            let t = (jd_tdb - J2000) / DAYS_PER_JULIAN_CENTURY;
            let p = pole(Body::Saturn, t);
            // Ring tilt toward the observer and toward the Sun.
            let (be, bs) = (latitude(p, -s.geometric), latitude(p, -s.from_sun));
            let beta = if be * bs > 0.0 { (be * bs).sqrt() } else { 0.0 };
            let v = if with_rings && alpha < 6.5 && beta < 27f64.to_radians() {
                -8.914 - 1.825 * beta.sin() + 0.026 * alpha - 0.378 * beta.sin() * (-2.25 * alpha).exp()
            } else if alpha <= 6.0 {
                poly(&[-8.95, -3.7e-04, 6.16e-04], alpha)
            } else {
                poly(&[-8.94, 2.446e-4, 2.672e-4, -1.505e-6, 4.767e-9], alpha.min(150.0))
            };
            (distance_term + v, alpha <= 150.0)
        }
        Body::Uranus => {
            let p = pole(Body::Uranus, 0.0);
            // Planetographic sub-observer and sub-solar latitudes (flattening
            // 0.0022927), averaged in size, in degrees.
            let graphic = |b: f64| (b.tan() / (1.0f64 - 0.002_292_7).powi(2)).atan().abs().to_degrees();
            let phi = (graphic(latitude(p, -s.geometric)) + graphic(latitude(p, -s.from_sun))) / 2.0;
            let mut v = -7.110 - 8.4e-04 * phi;
            if alpha > 3.1 {
                v += 6.587e-3 * alpha.min(154.0) + 1.045e-4 * alpha.min(154.0).powi(2);
            }
            (distance_term + v, alpha <= 154.0)
        }
        Body::Neptune => {
            // Neptune brightened between 1980 and 2000 and has held steady.
            let year = 2000.0 + (jd_tdb - J2000) / DAYS_PER_JULIAN_YEAR;
            let mut v = if year < 1980.0 {
                -6.89
            } else if year <= 2000.0 {
                -6.89 - 0.0054 * (year - 1980.0)
            } else {
                -7.00
            };
            if alpha > 1.9 && year > 2000.0 {
                v += 7.944e-3 * alpha.min(133.0) + 9.617e-5 * alpha.min(133.0).powi(2);
            }
            (distance_term + v, alpha <= 133.0)
        }
        Body::Pluto => {
            // V(1,0) and the phase coefficient the Astronomical Almanac uses;
            // Pluto's phase angle never passes 2°.
            (distance_term - 1.01 + 0.041 * alpha, alpha <= 2.0)
        }
    }
}

/// One band of Saturn's rings: radii from Saturn's centre, km; the normal
/// optical depth (the fraction of light passing straight through is
/// e^−depth); the albedo of its particles; and their colour, linear RGB
/// with the brightest channel at 1. Gaps between bands are empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingBand {
    pub inner_km: f64,
    pub outer_km: f64,
    pub depth: f64,
    pub albedo: f64,
    pub colour: [f64; 3],
}

/// Saturn's main rings, inside out. Edges, gaps and the ranges of optical
/// depth and albedo are NASA's Saturnian Rings Fact Sheet (NSSDCA): C ring
/// 74,658 to 91,975 km with the Maxwell gap at 87,491; B ring to 117,507;
/// the Cassini Division to 122,340; A ring to 136,780 with the Encke gap
/// at 133,410 and the Keeler gap at 136,487; the F ring at 139,826. Within
/// those ranges the values follow the rings' known structure: the C ring
/// faint and grey, the B ring's core opaque and brightest, the A ring
/// thinning outward. The faint D, G and E rings are not drawn.
pub const SATURN_RINGS: [RingBand; 13] = {
    const C: [f64; 3] = [0.86, 0.84, 0.80];
    const B: [f64; 3] = [1.0, 0.92, 0.80];
    const CASSINI: [f64; 3] = [0.88, 0.86, 0.83];
    const A: [f64; 3] = [0.97, 0.92, 0.84];
    const F: [f64; 3] = [0.95, 0.95, 0.95];
    const fn band(inner_km: f64, outer_km: f64, depth: f64, albedo: f64, colour: [f64; 3]) -> RingBand {
        RingBand { inner_km, outer_km, depth, albedo, colour }
    }
    [
        band(74_658.0, 82_000.0, 0.06, 0.13, C),
        band(82_000.0, 87_356.0, 0.10, 0.17, C),
        band(87_626.0, 91_975.0, 0.14, 0.22, C),
        band(91_975.0, 99_000.0, 1.0, 0.45, B),
        band(99_000.0, 110_000.0, 2.5, 0.55, B),
        band(110_000.0, 117_507.0, 1.6, 0.50, B),
        band(117_507.0, 122_340.0, 0.08, 0.30, CASSINI),
        band(122_340.0, 130_000.0, 0.70, 0.50, A),
        band(130_000.0, 133_410.0, 0.55, 0.50, A),
        band(133_735.0, 136_487.0, 0.45, 0.50, A),
        band(136_529.0, 136_780.0, 0.40, 0.50, A),
        band(139_801.0, 139_851.0, 0.10, 0.60, F),
        // Keeps the table in order to the end of what is drawn.
        band(139_851.0, 139_851.0, 0.0, 0.0, F),
    ]
};

/// The span the ring profile covers, km: the C ring's inner edge to just
/// past the F ring.
pub const RINGS_INNER_KM: f64 = 74_000.0;
pub const RINGS_OUTER_KM: f64 = 140_500.0;

/// The ring band at a distance from Saturn's centre, if any.
pub fn ring_at(km: f64) -> Option<&'static RingBand> {
    SATURN_RINGS.iter().find(|b| km >= b.inner_km && km < b.outer_km)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturns_rings_are_in_order_with_their_gaps() {
        for pair in SATURN_RINGS.windows(2) {
            assert!(pair[0].inner_km <= pair[0].outer_km && pair[0].outer_km <= pair[1].inner_km, "{pair:?}");
        }
        assert!(ring_at(80_000.0).is_some_and(|b| b.depth < 0.2), "the C ring is thin");
        assert!(ring_at(105_000.0).is_some_and(|b| b.depth > 2.0), "the B ring's core is opaque");
        assert!(ring_at(120_000.0).is_some_and(|b| b.depth < 0.1), "the Cassini Division is nearly empty");
        assert!(ring_at(133_500.0).is_none() && ring_at(87_491.0).is_none(), "the Encke and Maxwell gaps");
        assert!(ring_at(138_000.0).is_none() && ring_at(139_826.0).is_some(), "the F ring stands apart");
        assert!(RINGS_INNER_KM < SATURN_RINGS[0].inner_km && RINGS_OUTER_KM > SATURN_RINGS[12].outer_km);
    }

    fn at(body: Body, r: f64, d: f64, alpha_deg: f64) -> Sighting {
        // Observer along +y from the body, the Sun at angle alpha from it.
        let a = alpha_deg.to_radians();
        let to_observer = Vec3::new(0.0, 1.0, 0.0);
        let to_sun = Vec3::new(a.sin(), a.cos(), 0.0);
        Sighting { body, geometric: -to_observer * d, from_sun: -to_sun * r, apparent: to_observer }
    }

    #[test]
    fn familiar_brightness() {
        let jd = 2_461_384.0;
        // Jupiter at an average opposition, 4.2 AU away: −2.7 (−2.9 at a
        // perihelic one).
        let (v, ok) = magnitude(&at(Body::Jupiter, 5.2, 4.2, 0.0), jd, false);
        assert!(ok && (v + 2.70).abs() < 0.01, "{v}");
        // Venus near its greatest brilliancy, a crescent 0.4 AU away.
        let (v, _) = magnitude(&at(Body::Venus, 0.72, 0.4, 118.0), jd, false);
        assert!((-5.0..-4.5).contains(&v), "{v}");
        // The full Moon at its mean distance: −12.7; the half Moon: about −10.
        let mean = 384_400.0 / sky_core::astrometry::AU_KM;
        let (v, _) = magnitude(&at(Body::Moon, 1.0, mean, 0.0), jd, false);
        assert!((v + 12.73).abs() < 0.01, "{v}");
        let (v, _) = magnitude(&at(Body::Moon, 1.0, mean, 90.0), jd, false);
        assert!((-10.5..-9.8).contains(&v), "{v}");
        // The Sun from 1 AU.
        assert!((magnitude(&at(Body::Sun, 0.0, 1.0, 0.0), jd, false).0 + 26.74).abs() < 1e-12);
        // Venus crossing the Sun is outside the fitted range.
        assert!(!magnitude(&at(Body::Venus, 0.72, 0.28, 179.5), jd, false).1);
    }

    #[test]
    fn rings_brighten_saturn() {
        let jd = 2_455_000.0;
        let s = Sighting {
            body: Body::Saturn,
            geometric: Vec3::from_spherical(1.0, 0.5) * 9.0,
            from_sun: Vec3::from_spherical(1.0, 0.5) * 9.5,
            apparent: Vec3::from_spherical(1.0, 0.5),
        };
        let (globe, _) = magnitude(&s, jd, false);
        let (rings, _) = magnitude(&s, jd, true);
        assert!(rings <= globe, "{rings} vs {globe}");
    }
}
