// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Earth orientation: sidereal time and precession (IAU 2006).
//!
//! Nutation is not applied (it moves stars by up to 17″), so sidereal time
//! is mean, not apparent, and coordinates of date are mean coordinates.
//! The 23 mas frame bias between ICRS and the J2000 mean equator is also
//! ignored. The precession polynomials are meant for a few centuries either
//! side of J2000; thousands of years out they are only qualitative.

use crate::math::Mat3;
use crate::time::{J2000, centuries_since_j2000};
use std::f64::consts::TAU;

/// One arcsecond in radians.
pub const ARCSEC: f64 = TAU / (360.0 * 3600.0);

/// Earth rotation angle (IAU 2000), radians in [0, 2π).
pub fn earth_rotation_angle(jd_ut1: f64) -> f64 {
    let du = jd_ut1 - J2000;
    // The whole-day part of 1.0027…·du is whole turns, so only the
    // fraction of the date is carried at full size; this keeps precision.
    let turns = jd_ut1.fract() + 0.779_057_273_264_0 + 0.002_737_811_911_354_48 * du;
    (TAU * turns).rem_euclid(TAU)
}

/// Greenwich mean sidereal time (IAU 2006, Capitaine et al. 2003),
/// radians in [0, 2π). TT is taken equal to UT1, see [`crate::time`].
pub fn greenwich_mean_sidereal_time(jd_ut1: f64) -> f64 {
    let t = centuries_since_j2000(jd_ut1);
    let poly = 0.014_506
        + t * (4_612.156_534 + t * (1.391_581_7 + t * (-0.000_000_44 + t * (-0.000_029_956 + t * -0.000_000_036_8))));
    (earth_rotation_angle(jd_ut1) + poly * ARCSEC).rem_euclid(TAU)
}

/// Precession matrix from the J2000 mean equator and equinox (≈ ICRS) to
/// the mean equator and equinox of date: `v_date = P · v_j2000`.
///
/// Equatorial precession angles ζ, z, θ of the P03 model (Capitaine et al.
/// 2003; IERS Conventions 2010, eq. 5.40).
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
        let d = diff_time_seconds(greenwich_mean_sidereal_time(jd), hms(13.0, 10.0, 46.3668));
        assert!(d.abs() < 0.005, "off by {d} s");

        let jd = jd_from_calendar(1987, 4, 10.0 + (19.0 + 21.0 / 60.0) / 24.0);
        let d = diff_time_seconds(greenwich_mean_sidereal_time(jd), hms(8.0, 34.0, 57.0896));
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
}
