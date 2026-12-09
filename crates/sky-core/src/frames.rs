// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! The observer's local frame and the chain from catalogue to horizon.
//!
//! Local vectors are east-north-up (ENU). Azimuth is measured from north
//! through east, altitude up from the horizon. All angles are radians.

use crate::earth::{greenwich_mean_sidereal_time, precession_matrix};
use crate::math::{Mat3, Vec3};
use crate::time::years_since_j2000;
use std::f64::consts::TAU;

/// A place on Earth. Longitude is positive east.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observer {
    pub latitude: f64,
    pub longitude: f64,
}

impl Observer {
    pub fn from_degrees(latitude: f64, longitude: f64) -> Self {
        Self { latitude: latitude.clamp(-90.0, 90.0).to_radians(), longitude: longitude.to_radians() }
    }
}

/// Unit ENU vector for an altitude and azimuth.
pub fn enu_from_altaz(alt: f64, az: f64) -> Vec3 {
    let (sa, ca) = alt.sin_cos();
    let (sz, cz) = az.sin_cos();
    Vec3::new(ca * sz, ca * cz, sa)
}

/// Altitude in [-π/2, π/2] and azimuth in [0, 2π) of an ENU vector.
pub fn altaz_from_enu(v: Vec3) -> (f64, f64) {
    let v = v.normalize();
    let alt = v.z.clamp(-1.0, 1.0).asin();
    let az = v.x.atan2(v.y).rem_euclid(TAU);
    (alt, az)
}

/// Rotation from equatorial coordinates of date to ENU for a local
/// sidereal time and latitude.
pub fn equatorial_to_enu(lst: f64, latitude: f64) -> Mat3 {
    let (sl, cl) = lst.sin_cos();
    let (sp, cp) = latitude.sin_cos();
    Mat3::from_rows([-sl, cl, 0.0], [-sp * cl, -sp * sl, cp], [cp * cl, cp * sl, sp])
}

/// Everything that depends on time and place, computed once per frame.
#[derive(Clone, Copy, Debug)]
pub struct SkyFrame {
    pub jd_utc: f64,
    /// Julian years since J2000.0, for proper motion.
    pub years_since_j2000: f64,
    /// Local mean sidereal time, radians.
    pub lst: f64,
    /// ICRS → mean equator and equinox of date.
    pub precession: Mat3,
    /// Equatorial of date → ENU.
    pub eq_to_enu: Mat3,
    /// ICRS → ENU (the product of the two above).
    pub icrs_to_enu: Mat3,
}

impl SkyFrame {
    pub fn new(jd_utc: f64, observer: &Observer) -> Self {
        let lst = (greenwich_mean_sidereal_time(jd_utc) + observer.longitude).rem_euclid(TAU);
        let precession = precession_matrix(jd_utc);
        let eq_to_enu = equatorial_to_enu(lst, observer.latitude);
        Self {
            jd_utc,
            years_since_j2000: years_since_j2000(jd_utc),
            lst,
            precession,
            eq_to_enu,
            icrs_to_enu: eq_to_enu * precession,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{J2000, jd_from_calendar};
    use std::f64::consts::FRAC_PI_2;

    const EPS: f64 = 1e-12;

    fn altaz_of_radec(ra: f64, dec: f64, lst: f64, lat: f64) -> (f64, f64) {
        altaz_from_enu(equatorial_to_enu(lst, lat) * Vec3::from_spherical(ra, dec))
    }

    #[test]
    fn celestial_pole_sits_at_the_latitude_due_north() {
        for lat_deg in [-60.0f64, -5.0, 19.0, 51.5, 89.0] {
            let lat = lat_deg.to_radians();
            let (alt, az) = altaz_from_enu(equatorial_to_enu(1.234, lat) * Vec3::new(0.0, 0.0, 1.0));
            assert!((alt - lat).abs() < EPS);
            if lat_deg < 89.0 {
                assert!(az.abs() < EPS || (az - TAU).abs() < EPS, "az {az}");
            }
        }
    }

    #[test]
    fn meridian_transit() {
        // A star with RA equal to the sidereal time is on the meridian.
        let lat = 40f64.to_radians();
        let (alt, az) = altaz_of_radec(2.0, 10f64.to_radians(), 2.0, lat);
        assert!((alt - 60f64.to_radians()).abs() < EPS);
        assert!((az - TAU / 2.0).abs() < EPS, "south, got {az}");

        let (alt, az) = altaz_of_radec(2.0, 70f64.to_radians(), 2.0, lat);
        assert!((alt - 60f64.to_radians()).abs() < EPS);
        assert!(az.abs() < EPS || (az - TAU).abs() < EPS, "north, got {az}");
    }

    #[test]
    fn stars_rise_in_the_east() {
        // Six hours before transit, an equatorial star is on the east point.
        let (alt, az) = altaz_of_radec(3.0, 0.0, 3.0 - FRAC_PI_2, 0.7);
        assert!(alt.abs() < EPS);
        assert!((az - FRAC_PI_2).abs() < EPS, "az {az}");
    }

    #[test]
    fn altaz_round_trip() {
        let (alt, az) = altaz_from_enu(enu_from_altaz(0.3, 4.0));
        assert!((alt - 0.3).abs() < EPS && (az - 4.0).abs() < EPS);
    }

    #[test]
    fn sirius_from_greenwich() {
        // Sirius at 2026-01-15 22:00 UTC from Greenwich, checked against the
        // spherical-astronomy formulas for altitude and hour angle.
        let obs = Observer::from_degrees(51.4769, -0.0005);
        let jd = jd_from_calendar(2026, 1, 15.0 + 22.0 / 24.0);
        let f = SkyFrame::new(jd, &obs);
        let sirius = Vec3::from_spherical(
            (6.0 + 45.0 / 60.0 + 8.917 / 3600.0) * TAU / 24.0,
            -(16.0 + 42.0 / 60.0 + 58.02 / 3600.0f64).to_radians(),
        );
        let (alt, az) = altaz_from_enu(f.icrs_to_enu * sirius);
        let (ra, dec) = (f.precession * sirius).to_spherical();
        let h = f.lst - ra;
        let sin_alt = obs.latitude.sin() * dec.sin() + obs.latitude.cos() * dec.cos() * h.cos();
        assert!((alt - sin_alt.asin()).abs() < 1e-12);
        let az_formula = (-dec.cos() * h.sin())
            .atan2(obs.latitude.cos() * dec.sin() - obs.latitude.sin() * dec.cos() * h.cos())
            .rem_euclid(TAU);
        assert!((az - az_formula).abs() < 1e-12);
        // Sirius transits near 23:00 local time in mid January, low in the south.
        assert!(alt > 15f64.to_radians() && alt < 22f64.to_radians(), "alt {}", alt.to_degrees());
        assert!(az > 150f64.to_radians() && az < 180f64.to_radians(), "az {}", az.to_degrees());
    }

    #[test]
    fn frame_at_j2000_has_no_precession() {
        let f = SkyFrame::new(J2000, &Observer::from_degrees(0.0, 0.0));
        assert_eq!(f.years_since_j2000, 0.0);
    }
}
