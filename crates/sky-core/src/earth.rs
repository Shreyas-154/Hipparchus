// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Earth orientation, IAU 2006/2000A: frame bias, precession, nutation,
//! sidereal time and polar motion.
//!
//! The chain from the ICRS to the Earth's crust is the equinox-based one
//! of the IERS Conventions (2010): `W · R3(GAST) · N · P · B`, with
//! rotation matrices in the SOFA convention (see [`crate::math`]).
//! Checked against ERFA (tests/golden/earth_orientation.tsv) to better
//! than a milliarcsecond. The precession polynomials are meant for a few
//! centuries either side of J2000; thousands of years out they are only
//! qualitative.

use crate::math::Mat3;
use crate::nutation_series::{EPS, EPS_T, PSI, PSI_T, Term};
use crate::time::{J2000, centuries_since_j2000};
use std::f64::consts::TAU;

/// One arcsecond in radians.
pub const ARCSEC: f64 = TAU / (360.0 * 3600.0);
const MICROARCSEC: f64 = ARCSEC * 1e-6;
/// Arcseconds in a full turn.
const TURN_ARCSEC: f64 = 1_296_000.0;

/// The Earth's rate of rotation relative to the stars, radians per second
/// (the rate of the Earth rotation angle: 1.0027… turns per day of UT1).
pub const EARTH_ROTATION_RATE: f64 = TAU * (1.0 + 0.002_737_811_911_354_48) / 86_400.0;

/// Earth rotation angle (IAU 2000), radians in [0, 2π).
pub fn earth_rotation_angle(jd_ut1: f64) -> f64 {
    let du = jd_ut1 - J2000;
    // The whole-day part of 1.0027…·du is whole turns, so only the
    // fraction of the date is carried at full size; this keeps precision.
    let turns = jd_ut1.fract() + 0.779_057_273_264_0 + 0.002_737_811_911_354_48 * du;
    (TAU * turns).rem_euclid(TAU)
}

/// Greenwich mean sidereal time (IAU 2006), radians in [0, 2π).
pub fn greenwich_mean_sidereal_time(jd_ut1: f64, jd_tt: f64) -> f64 {
    let t = centuries_since_j2000(jd_tt);
    let poly = 0.014_506
        + t * (4_612.156_534 + t * (1.391_581_7 + t * (-0.000_000_44 + t * (-0.000_029_956 + t * -0.000_000_036_8))));
    (earth_rotation_angle(jd_ut1) + poly * ARCSEC).rem_euclid(TAU)
}

/// Precession from the J2000 mean equator and equinox to the mean equator
/// and equinox of date: `v_date = P · v_j2000`. Equatorial angles ζ, z, θ
/// of the P03 model (IERS Conventions 2010, eq. 5.40).
pub fn precession_matrix(jd_tt: f64) -> Mat3 {
    let t = centuries_since_j2000(jd_tt);
    let zeta = 2.650_545
        + t * (2_306.083_227 + t * (0.298_849_9 + t * (0.018_018_28 + t * (-0.000_005_971 + t * -0.000_000_317_3))));
    let z = -2.650_545
        + t * (2_306.077_181 + t * (1.092_734_8 + t * (0.018_268_37 + t * (-0.000_028_596 + t * -0.000_000_290_4))));
    let theta =
        t * (2_004.191_903 + t * (-0.429_493_4 + t * (-0.041_822_64 + t * (-0.000_007_089 + t * -0.000_000_127_4))));
    Mat3::rot_z(-z * ARCSEC) * Mat3::rot_y(theta * ARCSEC) * Mat3::rot_z(-zeta * ARCSEC)
}

/// Frame bias from the ICRS to the J2000 mean equator and equinox, about
/// 23 mas (IERS Conventions 2010, eq. 5.33).
pub fn frame_bias() -> Mat3 {
    let (d_alpha0, xi0, eta0) = (-0.014_6 * ARCSEC, -0.016_617_0 * ARCSEC, -0.006_819_2 * ARCSEC);
    Mat3::rot_x(-eta0) * Mat3::rot_y(xi0) * Mat3::rot_z(d_alpha0)
}

/// Mean obliquity of the ecliptic (IAU 2006), radians.
pub fn mean_obliquity(jd_tt: f64) -> f64 {
    let t = centuries_since_j2000(jd_tt);
    (84_381.406
        + t * (-46.836_769 + t * (-0.000_183_1 + t * (0.002_003_40 + t * (-0.000_000_576 + t * -0.000_000_043_4)))))
        * ARCSEC
}

/// The 14 fundamental arguments of the nutation theory, radians: the
/// Delaunay arguments l, l', F, D, Ω, then the mean longitudes of Mercury
/// to Neptune and the general precession in longitude (IERS Conventions
/// 2003/2010, eqs. 5.43 and 5.44).
pub fn fundamental_arguments(jd_tt: f64) -> [f64; 14] {
    let t = centuries_since_j2000(jd_tt);
    let delaunay = |c: [f64; 5]| {
        let arcsec = c[0] + t * (c[1] + t * (c[2] + t * (c[3] + t * c[4])));
        (arcsec % TURN_ARCSEC) * ARCSEC
    };
    [
        delaunay([485_868.249_036, 1_717_915_923.217_8, 31.879_2, 0.051_635, -0.000_244_70]),
        delaunay([1_287_104.793_05, 129_596_581.048_1, -0.553_2, 0.000_136, -0.000_011_49]),
        delaunay([335_779.526_232, 1_739_527_262.847_8, -12.751_2, -0.001_037, 0.000_004_17]),
        delaunay([1_072_260.703_69, 1_602_961_601.209_0, -6.370_6, 0.006_593, -0.000_031_69]),
        delaunay([450_160.398_036, -6_962_890.543_1, 7.472_2, 0.007_702, -0.000_059_39]),
        (4.402_608_842 + 2_608.790_314_157_4 * t) % TAU,
        (3.176_146_697 + 1_021.328_554_621_1 * t) % TAU,
        (1.753_470_314 + 628.307_584_999_1 * t) % TAU,
        (6.203_480_913 + 334.061_242_670_0 * t) % TAU,
        (0.599_546_497 + 52.969_096_264_1 * t) % TAU,
        (0.874_016_757 + 21.329_910_496_0 * t) % TAU,
        (5.481_293_872 + 7.478_159_856_7 * t) % TAU,
        (5.311_886_287 + 3.813_303_563_8 * t) % TAU,
        (0.024_381_75 + 0.000_005_386_91 * t) * t,
    ]
}

/// Nutation in longitude and obliquity, radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nutation {
    pub dpsi: f64,
    pub deps: f64,
}

fn sum_series(terms: &[Term], args: &[f64; 14]) -> f64 {
    terms
        .iter()
        .map(|(k, s, c)| {
            let arg: f64 = k.iter().zip(args).map(|(&m, a)| f64::from(m) * a).sum();
            let (sin, cos) = arg.sin_cos();
            s * sin + c * cos
        })
        .sum()
}

/// IAU 2000A nutation with the IAU 2006 adjustments, from the full series
/// of the IERS Conventions (2010), tables 5.3a and 5.3b.
pub fn nutation(jd_tt: f64) -> Nutation {
    let t = centuries_since_j2000(jd_tt);
    let args = fundamental_arguments(jd_tt);
    Nutation {
        dpsi: (sum_series(PSI, &args) + t * sum_series(PSI_T, &args)) * MICROARCSEC,
        deps: (sum_series(EPS, &args) + t * sum_series(EPS_T, &args)) * MICROARCSEC,
    }
}

/// Rotation from the mean to the true equator and equinox of date.
pub fn nutation_matrix(mean_obliquity: f64, n: Nutation) -> Mat3 {
    Mat3::rot_x(-(mean_obliquity + n.deps)) * Mat3::rot_z(-n.dpsi) * Mat3::rot_x(mean_obliquity)
}

/// Everything about the celestial pole and equinox for one instant.
#[derive(Clone, Copy, Debug)]
pub struct PoleAndEquinox {
    /// ICRS → true equator and equinox of date: `N · P · B`.
    pub npb: Mat3,
    pub nutation: Nutation,
    pub mean_obliquity: f64,
}

pub fn pole_and_equinox(jd_tt: f64) -> PoleAndEquinox {
    let nutation = nutation(jd_tt);
    let mean_obliquity = mean_obliquity(jd_tt);
    let npb = nutation_matrix(mean_obliquity, nutation) * precession_matrix(jd_tt) * frame_bias();
    PoleAndEquinox { npb, nutation, mean_obliquity }
}

/// The equation of the equinoxes, radians: apparent minus mean sidereal
/// time. Includes the two largest complementary terms (IERS Conventions
/// 2010, table 5.2e); the rest are below 0.03 mas together.
pub fn equation_of_equinoxes(jd_tt: f64, pe: &PoleAndEquinox) -> f64 {
    let omega = fundamental_arguments(jd_tt)[4];
    pe.nutation.dpsi * pe.mean_obliquity.cos() + (2_640.96 * omega.sin() + 63.52 * (2.0 * omega).sin()) * MICROARCSEC
}

/// Greenwich apparent sidereal time (IAU 2006/2000A), radians in [0, 2π).
pub fn apparent_sidereal_time(jd_ut1: f64, jd_tt: f64, pe: &PoleAndEquinox) -> f64 {
    (greenwich_mean_sidereal_time(jd_ut1, jd_tt) + equation_of_equinoxes(jd_tt, pe)).rem_euclid(TAU)
}

/// Polar motion matrix (SOFA `pom00`): from the true equator of date,
/// rotated by sidereal time, to the Earth's crust. `xp`, `yp` in radians.
pub fn polar_motion(xp: f64, yp: f64, jd_tt: f64) -> Mat3 {
    // s', the TIO locator: −47 µas per century.
    let sp = -47e-6 * ARCSEC * centuries_since_j2000(jd_tt);
    Mat3::rot_x(-yp) * Mat3::rot_y(-xp) * Mat3::rot_z(sp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;
    use crate::time::jd_from_calendar;

    fn hms(h: f64, m: f64, s: f64) -> f64 {
        (h + m / 60.0 + s / 3600.0) * TAU / 24.0
    }

    /// Difference of two angles in seconds of time, wrapped to ±12 h.
    fn diff_time_seconds(a: f64, b: f64) -> f64 {
        let d = (a - b + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        d / TAU * 86_400.0
    }

    #[test]
    fn sidereal_time_matches_meeus() {
        // Meeus examples 12.a and 12.b (IAU 1982 model; the 2006 model
        // agrees to well under a millisecond for this date).
        let jd = jd_from_calendar(1987, 4, 10.0);
        let d = diff_time_seconds(greenwich_mean_sidereal_time(jd, jd), hms(13.0, 10.0, 46.3668));
        assert!(d.abs() < 0.005, "off by {d} s");

        let jd = jd_from_calendar(1987, 4, 10.0 + (19.0 + 21.0 / 60.0) / 24.0);
        let d = diff_time_seconds(greenwich_mean_sidereal_time(jd, jd), hms(8.0, 34.0, 57.0896));
        assert!(d.abs() < 0.005, "off by {d} s");
    }

    #[test]
    fn precession_is_a_rotation_by_theta_of_the_pole() {
        let p = precession_matrix(J2000 + 36_525.0);
        let pole_of_date = p.transpose() * Vec3::new(0.0, 0.0, 1.0);
        let moved = pole_of_date.angle_to(Vec3::new(0.0, 0.0, 1.0)) / ARCSEC;
        let theta = 2_004.191_903 - 0.429_493_4 - 0.041_822_64 - 0.000_007_089 - 0.000_000_127_4;
        assert!((moved - theta).abs() < 1e-6, "{moved} vs {theta}");

        let at_epoch = precession_matrix(J2000);
        for (row, id) in at_epoch.rows.iter().zip(Mat3::IDENTITY.rows) {
            for (a, b) in row.iter().zip(id) {
                assert!((a - b).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn precession_matches_meeus_theta_persei() {
        // Meeus example 21.b: θ Persei from J2000.0 to 2028 Nov 13.19 TD,
        // proper motion applied linearly in α and δ as Meeus does.
        let jd = 2_462_088.69;
        let years = (jd - J2000) / 365.25;
        let ra = hms(2.0, 44.0, 11.986 + 0.034_25 * years);
        let dec = (49.0 + 13.0 / 60.0 + (42.48 - 0.0895 * years) / 3600.0).to_radians();
        let v = precession_matrix(jd) * Vec3::from_spherical(ra, dec);
        let (ra2, dec2) = v.to_spherical();
        let want_ra = hms(2.0, 46.0, 11.331);
        let want_dec = (49.0 + 20.0 / 60.0 + 54.54 / 3600.0f64).to_radians();
        // Meeus uses the IAU 1976 model; it differs from P03 by about 0.1″ here.
        let dra = (ra2 - want_ra) * dec2.cos() / ARCSEC;
        let ddec = (dec2 - want_dec) / ARCSEC;
        assert!(dra.abs() < 0.3 && ddec.abs() < 0.3, "Δα cosδ = {dra}″, Δδ = {ddec}″");
    }

    /// Every value agrees with ERFA (the IAU's reference software) within
    /// 1 milliarcsecond, for ten dates from 1900 to 2100.
    #[test]
    fn matches_erfa() {
        const MAS: f64 = ARCSEC / 1000.0;
        let golden = include_str!("../../../tests/golden/earth_orientation.tsv");
        let mut rows = 0;
        let mut worst = [0.0f64; 6];
        for line in golden.lines().filter(|l| !l.starts_with('#') && !l.starts_with("label")) {
            let c: Vec<&str> = line.split('\t').collect();
            let num = |i: usize| c[i].parse::<f64>().unwrap();
            let (jd_tt, jd_ut1, xp, yp) = (num(1), num(2), num(3) * ARCSEC, num(4) * ARCSEC);
            let pe = pole_and_equinox(jd_tt);
            let gast = apparent_sidereal_time(jd_ut1, jd_tt, &pe);
            let c2t = polar_motion(xp, yp, jd_tt) * Mat3::rot_z(gast) * pe.npb;
            let wrap = |a: f64| (a + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            let max_diff = |m: &Mat3, first: usize| {
                (0..9).map(|k| (m.rows[k / 3][k % 3] - num(first + k)).abs()).fold(0.0, f64::max)
            };
            let diffs = [
                wrap(greenwich_mean_sidereal_time(jd_ut1, jd_tt) - num(5)).abs(),
                wrap(gast - num(6)).abs(),
                (pe.nutation.dpsi - num(7)).abs(),
                (pe.nutation.deps - num(8)).abs(),
                max_diff(&pe.npb, 10),
                max_diff(&c2t, 19),
            ];
            for (w, d) in worst.iter_mut().zip(diffs) {
                *w = w.max(d);
            }
            assert!((pe.mean_obliquity - num(9)).abs() < 1e-12, "{}: obliquity", c[0]);
            assert!(diffs.iter().all(|&d| d < MAS), "{}: differences (mas) {:?}", c[0], diffs.map(|d| d / MAS));
            rows += 1;
        }
        assert_eq!(rows, 10);
        eprintln!("worst difference from ERFA, mas: {:?}", worst.map(|d| d / MAS));
    }
}
