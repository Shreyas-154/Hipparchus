// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where stars are seen, checked against ERFA (tests/golden, written by
//! tools/pipeline/golden.py): proper motion, parallax, light bending,
//! aberration, Earth orientation and refraction, all together, for eight
//! stars from five observatories on five dates.

use sky_core::astrometry::{AU_KM, earth_orbit};
use sky_core::earth::ARCSEC;
use sky_core::frames::{altaz_from_enu, enu_from_altaz};
use sky_core::time::{EarthOrientation, EopDay, MJD_ZERO, SECONDS_PER_DAY};
use sky_core::{Atmosphere, Observer, SkyFrame, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The project's accuracy bar is one arcsecond against ERFA. The code does
/// far better, so the tests hold it to tighter margins that would catch a
/// regression still inside the bar, such as losing diurnal aberration
/// (0.3″): 0.05″ for positions, 0.25″ with refraction (where the scale
/// height in B differs slightly from ERFA's empirical one).
const POSITION: f64 = 0.05 * ARCSEC;
const REFRACTED: f64 = 0.25 * ARCSEC;
/// Refraction is compared only from this altitude up; below it ERFA's own
/// model (the tan z series alone) is not meant to be accurate.
const REFRACTION_FROM_DEG: f64 = 15.0;

fn data_rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines().filter(|l| !l.starts_with('#')).skip(1).map(|l| l.split('\t').collect())
}

#[test]
fn observed_places_match_erfa() {
    let golden = include_str!("../../../tests/golden/observed_places.tsv");
    let mas = ARCSEC / 1000.0;
    let (mut rows, mut refracted_rows) = (0, 0);
    // Worst differences: observed position, apparent RA/Dec, refracted.
    let mut worst = [(0.0f64, String::new()), (0.0, String::new()), (0.0, String::new())];
    let mut note = |slot: usize, err: f64, what: &str| {
        if err > worst[slot].0 {
            worst[slot] = (err, what.to_string());
        }
    };

    for c in data_rows(golden) {
        let v: Vec<f64> = c.iter().map(|s| s.parse().unwrap_or(f64::NAN)).collect();
        let what = format!("{} from {}, MJD {}", c[0], c[1], c[2]);
        let mjd = v[2];

        // Earth orientation as the IERS would give it: constant over the
        // few days around the date.
        let eop = EarthOrientation {
            leap_seconds: vec![(mjd.floor() - 400.0, v[3])],
            days: (-1..=2)
                .map(|d| EopDay { mjd: mjd.floor() + f64::from(d), xp: v[5], yp: v[6], dut1: v[4], predicted: false })
                .collect(),
        };
        let observer = Observer::from_degrees(v[7], v[8]).at_height(v[9]);
        let frame = SkyFrame::new(mjd + MJD_ZERO, &observer, &eop, None, None);

        // The star as the data pipeline stores it: the J2000 direction and
        // its proper motion as a tangent vector, moved on linearly.
        let (ra, dec) = (v[10].to_radians(), v[11].to_radians());
        let east = Vec3::new(-ra.sin(), ra.cos(), 0.0);
        let north = Vec3::new(-dec.sin() * ra.cos(), -dec.sin() * ra.sin(), dec.cos());
        let velocity = (east * v[12] + north * v[13]) * mas;
        let at_date = (Vec3::from_spherical(ra, dec) + velocity * frame.years_since_j2000).normalize();
        let astrometric = frame.astrometry.parallax(at_date, v[14] * mas);

        // Without air.
        let seen = frame.observed(astrometric);
        let err = seen.angle_to(enu_from_altaz(FRAC_PI_2 - v[16], v[15]));
        assert!(err < POSITION, "{what}: observed place off by {:.4}″", err / ARCSEC);
        note(0, err, &what);

        let apparent = (frame.npb * frame.apparent(astrometric)).to_spherical();
        let err = Vec3::from_spherical(apparent.0, apparent.1).angle_to(Vec3::from_spherical(v[17], v[18]));
        assert!(err < POSITION, "{what}: apparent place off by {:.4}″", err / ARCSEC);
        note(1, err, &what);

        // Through the air.
        let air = Atmosphere { pressure_hpa: v[19], temperature_c: v[20] };
        let refracted = SkyFrame::new(mjd + MJD_ZERO, &observer, &eop, Some(&air), None).observed(astrometric);
        let erfa = enu_from_altaz(FRAC_PI_2 - v[22], v[21]);
        if altaz_from_enu(erfa).0.to_degrees() >= REFRACTION_FROM_DEG {
            let err = refracted.angle_to(erfa);
            assert!(err < REFRACTED, "{what}: refracted place off by {:.4}″", err / ARCSEC);
            note(2, err, &what);
            refracted_rows += 1;
        }
        rows += 1;
    }
    assert_eq!(rows, 200);
    assert!(refracted_rows > 40, "only {refracted_rows} rows high enough to test refraction");
    for ((err, what), name) in worst.iter().zip(["observed (no air)", "apparent RA/Dec", "refracted"]) {
        eprintln!("worst {name}: {:.4}″ ({what})", err / ARCSEC);
    }
}

#[test]
fn earth_orbit_matches_erfa() {
    let golden = include_str!("../../../tests/golden/earth_orbit.tsv");
    let (mut worst_pos, mut worst_vel) = (0.0f64, 0.0f64);
    for c in data_rows(golden) {
        let v: Vec<f64> = c.iter().map(|s| s.parse().unwrap_or(f64::NAN)).collect();
        let (position, velocity) = earth_orbit(v[0]);
        // The orbit is the Earth-Moon barycentre's around the Sun, compared
        // with the Earth's own: the Moon moves the Earth 4700 km and 13 m/s,
        // and the Sun's motion around the barycentre adds up to 13 m/s.
        let pos_au = (position - Vec3::new(v[1], v[2], v[3])).length();
        let vel_m_s = (velocity - Vec3::new(v[4], v[5], v[6])).length() * AU_KM * 1000.0 / SECONDS_PER_DAY;
        assert!(pos_au < 2e-4, "JD {}: position off by {pos_au} AU", v[0]);
        assert!(vel_m_s < 35.0, "JD {}: velocity off by {vel_m_s} m/s", v[0]);
        worst_pos = worst_pos.max(pos_au);
        worst_vel = worst_vel.max(vel_m_s);
    }
    eprintln!("worst Earth orbit: {worst_pos:.2e} AU, {worst_vel:.1} m/s");
}
