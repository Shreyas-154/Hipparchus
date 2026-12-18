// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Sun, Moon and planets checked against JPL Horizons, and stars
//! against ERFA with the Earth's orbit from DE440 (tests/golden, written by
//! tools/pipeline/golden.py). The ephemeris is an excerpt of DE440 with the
//! records these dates need, written in the same SPK format as the full
//! file.

use sky_core::earth::ARCSEC;
use sky_core::frames::{altaz_from_enu, enu_from_altaz};
use sky_core::time::{EarthOrientation, EopDay, MJD_ZERO};
use sky_core::{Body, Observer, SkyFrame, Vec3};
use sky_ephem::{Spk, physical, view};
use std::f64::consts::FRAC_PI_2;

const EXCERPT: &[u8] = include_bytes!("../../../tests/golden/de440_excerpt.bsp");

/// The project's bar is 1″; positions are held to a tighter margin.
/// Horizons measures right ascension from the IAU 1976/80 equinox
/// (corrected with IERS data), which it states is 53 mas from the
/// IAU 2006/2000A one used here; that offset is removed first.
const POSITION: f64 = 0.1 * ARCSEC;

/// Azimuth and elevation are compared more loosely, for a reason of
/// convention, not accuracy. Hipparchus, like ERFA, turns the ground under
/// the sky by polar motion as a rigid rotation, so azimuth is measured from
/// the ground's own north, fixed to the terrain and to telescope mounts.
/// Horizons measures it from the instantaneous rotation pole, as classical
/// astronomy did. The two differ by up to |polar motion| / cos(latitude):
/// about 2″ at 78° north, a few tenths of an arcsecond at mid-latitudes.
/// The local frame itself is checked against ERFA in sky-core (0.05″).
fn local_frame_allowance(xp: f64, yp: f64, latitude_deg: f64) -> f64 {
    (xp.hypot(yp) / latitude_deg.to_radians().cos() + 0.1) * ARCSEC
}

fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines().filter(|l| !l.starts_with('#')).skip(1).map(|l| l.split('\t').collect())
}

/// Earth orientation constant over the days around `mjd`, as the IERS
/// would give it.
fn earth_orientation(mjd: f64, tai_utc: f64, dut1: f64, xp: f64, yp: f64) -> EarthOrientation {
    EarthOrientation {
        leap_seconds: vec![(mjd.floor() - 400.0, tai_utc)],
        days: (-1..=2).map(|d| EopDay { mjd: mjd.floor() + f64::from(d), xp, yp, dut1, predicted: false }).collect(),
    }
}

#[test]
fn sun_moon_and_planets_match_horizons() {
    let spk = Spk::parse(EXCERPT).unwrap();
    let golden = include_str!("../../../tests/golden/sun_moon_planets.tsv");
    let mut worst: [(f64, String); 6] = Default::default();
    let mut note = |slot: usize, err: f64, what: &str| {
        if err > worst[slot].0 {
            worst[slot] = (err, what.to_string());
        }
    };
    let mut ra_offsets = Vec::new();
    let mut checked = 0;
    for c in rows(golden) {
        let num = |i: usize| c[i].parse::<f64>().unwrap_or(f64::NAN);
        let body = Body::from_name(c[0]).unwrap();
        let what = format!("{} from {}, MJD {}", c[0], c[1], c[2]);
        let mjd = num(2);
        let eop = earth_orientation(mjd, num(3), num(4), num(5), num(6));
        let observer = Observer::from_degrees(num(7), num(8)).at_height(num(9));
        let frame = SkyFrame::new(mjd + MJD_ZERO, &observer, &eop, None, Some(&spk));
        assert!(frame.from_ephemeris, "{what}: the excerpt should cover this date");
        let v = view(&frame, &spk, body).unwrap();

        // Apparent right ascension and declination of date.
        let (ra, dec) = (frame.npb * v.sighting.apparent).to_spherical();
        let (h_ra, h_dec) = (num(10).to_radians(), num(11).to_radians());
        let d_ra = (ra - h_ra + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        ra_offsets.push(d_ra);
        note(5, (dec - h_dec).abs(), &what);

        // Azimuth and elevation, without air.
        let err = v.topocentric.angle_to(enu_from_altaz(num(13).to_radians(), num(12).to_radians()));
        let allowed = local_frame_allowance(num(5), num(6), num(7));
        assert!(err < allowed, "{what}: azimuth and elevation off by {:.4}″", err / ARCSEC);
        note(0, err, &what);

        // For the giant planets DE440 gives the centre of mass of the planet
        // and its moons; Horizons gives the planet's centre, from JPL's
        // satellite ephemerides, which also refine the orbits of Uranus and
        // Neptune since DE440. They differ by up to 300 km for Jupiter and
        // Saturn (the moons) and 1000 km for Uranus by 2026: a few parts in
        // ten million, under 0.06″ on the sky. Pluto likewise: DE440 gives
        // the centre of mass of Pluto and Charon, 2100 km from Pluto's
        // centre. Elsewhere the distances agree to a millimetre.
        let distance = (v.sighting.distance() - num(17)).abs() / num(17);
        let giant = matches!(body, Body::Jupiter | Body::Saturn | Body::Uranus | Body::Neptune | Body::Pluto);
        let allowed = if giant { 5e-7 } else { 1e-8 };
        assert!(distance < allowed, "{what}: distance off by {distance:e} of itself");
        note(1, distance, &what);

        let lit = (v.sighting.illuminated() * 100.0 - num(15)).abs();
        assert!(lit < 0.01, "{what}: illuminated {}% vs {}%", v.sighting.illuminated() * 100.0, num(15));
        note(2, lit, &what);

        let diameter = 2.0 * v.angular_radius / ARCSEC;
        let size = (diameter - num(16)).abs() / num(16);
        assert!(size < 1e-3, "{what}: diameter {diameter}″ vs {}″", num(16));
        note(3, size, &what);

        if c[14] != "n.a." {
            let (mag, _) = physical::magnitude(&v.sighting, frame.times.tdb, true);
            let err = (mag - num(14)).abs();
            // Mars has small tabulated corrections for the face turned to
            // us and its season (Mallama and Hilton, up to about ±0.1);
            // Hipparchus leaves them out.
            let allowed = if body == Body::Mars { 0.15 } else { 0.02 };
            assert!(err < allowed, "{what}: magnitude {mag:.3} vs {}", num(14));
            note(4, err, &what);
        }
        checked += 1;
    }
    assert_eq!(checked, 200);

    // Right ascension: one common offset (the equinox), then the rest.
    let mean = ra_offsets.iter().sum::<f64>() / ra_offsets.len() as f64;
    let spread = ra_offsets.iter().map(|d| (d - mean).abs()).fold(0.0, f64::max);
    eprintln!("RA minus Horizons: mean {:.4}″, spread {:.4}″", mean / ARCSEC, spread / ARCSEC);
    assert!((mean / ARCSEC - 0.053).abs() < 0.01, "the equinox offset should be about 53 mas");
    assert!(spread < POSITION, "right ascension varies by {:.4}″ beyond the equinox offset", spread / ARCSEC);

    let names = ["az/el", "distance (fraction)", "lit (%)", "diameter (fraction)", "magnitude", "declination"];
    for ((err, what), name) in worst.iter().zip(names) {
        let shown = if name == "az/el" || name == "declination" { err / ARCSEC } else { *err };
        eprintln!("worst {name}: {shown:.3e} ({what})");
    }
    assert!(worst[5].0 < POSITION, "declination off by {:.4}″", worst[5].0 / ARCSEC);
}

#[test]
fn stars_match_erfa_with_the_de440_orbit() {
    // The same star cases as sky-core's test, with the Earth's position and
    // velocity from DE440 instead of mean elements.
    let spk = Spk::parse(EXCERPT).unwrap();
    let golden = include_str!("../../../tests/golden/observed_places.tsv");
    let mas = ARCSEC / 1000.0;
    let mut worst: f64 = 0.0;
    for c in rows(golden) {
        let v: Vec<f64> = c.iter().map(|s| s.parse().unwrap_or(f64::NAN)).collect();
        let mjd = v[2];
        let eop = earth_orientation(mjd, v[3], v[4], v[5], v[6]);
        let observer = Observer::from_degrees(v[7], v[8]).at_height(v[9]);
        let frame = SkyFrame::new(mjd + MJD_ZERO, &observer, &eop, None, Some(&spk));
        assert!(frame.from_ephemeris);
        let (ra, dec) = (v[10].to_radians(), v[11].to_radians());
        let east = Vec3::new(-ra.sin(), ra.cos(), 0.0);
        let north = Vec3::new(-dec.sin() * ra.cos(), -dec.sin() * ra.sin(), dec.cos());
        let velocity = (east * v[12] + north * v[13]) * mas;
        let at_date = (Vec3::from_spherical(ra, dec) + velocity * frame.years_since_j2000).normalize();
        let seen = frame.observed(frame.astrometry.parallax(at_date, v[14] * mas));
        let err = seen.angle_to(enu_from_altaz(FRAC_PI_2 - v[16], v[15]));
        worst = worst.max(err);
        let _ = altaz_from_enu(seen);
    }
    eprintln!("worst star place with DE440: {:.4}″", worst / ARCSEC);
    // ERFA's own Earth orbit (epv00) is good to a few km and mm/s.
    assert!(worst < 0.005 * ARCSEC, "stars off by {:.4}″", worst / ARCSEC);
}

/// Angle difference in degrees, wrapped to ±180.
fn wrapped(a: f64, b: f64) -> f64 {
    (a - b + 180.0).rem_euclid(360.0) - 180.0
}

/// The rotation models (IAU 2015): the points of each surface facing the
/// observer and the Sun, and the north pole's position angle on the sky,
/// against Horizons, which uses the same models. Latitudes are compared as
/// planetodetic ones, as Horizons gives them: on Saturn, flattened by a
/// tenth, these differ from the direction's latitude by up to 5°.
#[test]
fn surfaces_face_as_horizons_says() {
    use sky_core::astrometry::C_AU_PER_DAY;
    let spk = Spk::parse(EXCERPT).unwrap();
    let golden = include_str!("../../../tests/golden/orientation.tsv");
    let mut worst: [(f64, String); 4] = Default::default();
    let mut checked = 0;
    for c in rows(golden) {
        let num = |i: usize| c[i].parse::<f64>().unwrap_or(f64::NAN);
        let body = Body::from_name(c[0]).unwrap();
        let what = format!("{} from {}, MJD {}", c[0], c[1], c[2]);
        let mjd = num(2);
        let eop = earth_orientation(mjd, num(3), num(4), num(5), num(6));
        let observer = Observer::from_degrees(num(7), num(8)).at_height(num(9));
        let frame = SkyFrame::new(mjd + MJD_ZERO, &observer, &eop, None, Some(&spk));
        let v = view(&frame, &spk, body).unwrap();
        // Turned as it was when the light left it.
        let o = sky_ephem::orientation(body, frame.times.tdb - v.sighting.distance() / C_AU_PER_DAY).unwrap();
        let flat = sky_ephem::polar_ratio(body);
        let west = c[10] == "1";
        let place = |toward: Vec3| {
            let b = o.to_body(toward);
            let east = b.y.atan2(b.x).to_degrees();
            // Where the line toward it meets the surface, as a planetodetic
            // latitude (that of the surface's normal there).
            let lat = b.z.atan2(b.x.hypot(b.y) * flat * flat).to_degrees();
            ((if west { -east } else { east }).rem_euclid(360.0), lat)
        };
        let (lon, lat) = place(-v.sighting.apparent);
        let mut note = |slot: usize, err: f64| {
            if err.abs() > worst[slot].0 {
                worst[slot] = (err.abs(), what.clone());
            }
        };
        note(0, wrapped(lon, num(11)) * lat.to_radians().cos());
        note(1, lat - num(12));
        if body != Body::Moon || num(14).abs() < 90.0 {
            let (sun_lon, sun_lat) = place(-v.sighting.from_sun.normalize());
            note(2, (wrapped(sun_lon, num(13)) * sun_lat.to_radians().cos()).hypot(sun_lat - num(14)));
        }
        // The pole's position angle, east of north, on the apparent sky.
        let u = frame.npb * v.sighting.apparent;
        let p = frame.npb * o.z;
        let north = (Vec3::new(0.0, 0.0, 1.0) - u * u.z).normalize();
        let east = Vec3::new(0.0, 0.0, 1.0).cross(u).normalize();
        let angle = p.dot(east).atan2(p.dot(north)).to_degrees().rem_euclid(360.0);
        note(3, wrapped(angle, num(15)));
        assert_eq!(p.dot(u) < 0.0, num(16) > 0.0, "{what}: the pole on the near side");
        checked += 1;
    }
    eprintln!("orientation against Horizons, worst (degrees): {worst:?}");
    assert_eq!(checked, 90);
    // Mercury's libration (0.01°), left out of the model, is most of what remains.
    let limits = [0.02, 0.01, 0.02, 0.005];
    for ((err, what), limit) in worst.iter().zip(limits) {
        assert!(*err < limit, "{err}° at {what}");
    }
}

/// The major moons and the planets' centres against Horizons: apparent
/// places (after the 53 mas equinox offset, as above), each moon's
/// separation from its planet, its magnitude, and whether it is in its
/// planet's shadow, in front of it or hidden behind it.
#[test]
fn moons_match_horizons() {
    use sky_ephem::{Moon, MoonEphemeris, centre_planets, moon_views, solar_system};
    let spk = Spk::parse(EXCERPT).unwrap();
    let moons = MoonEphemeris::parse(include_bytes!("../../../tests/golden/moons_excerpt.bin")).unwrap();
    let golden = include_str!("../../../tests/golden/moons.tsv");
    let mut ra_offsets = Vec::new();
    let mut worst: [(f64, String); 3] = Default::default();
    let mut checked = 0;
    for c in rows(golden) {
        let num = |i: usize| c[i].parse::<f64>().unwrap_or(f64::NAN);
        let what = format!("{} from {}, MJD {}", c[0], c[1], c[2]);
        let mjd = num(2);
        let eop = earth_orientation(mjd, num(3), num(4), num(5), num(6));
        let observer = Observer::from_degrees(num(7), num(8)).at_height(num(9));
        let frame = SkyFrame::new(mjd + MJD_ZERO, &observer, &eop, None, Some(&spk));
        let mut bodies = solar_system(&frame, &spk);
        centre_planets(&frame, &moons, &mut bodies);
        let views = moon_views(&frame, &moons, &spk, &bodies);
        let (apparent, moon) = match Moon::from_name(c[0]) {
            Some(m) => {
                let v = views.iter().find(|v| v.moon == m).unwrap_or_else(|| panic!("{what}: not placed"));
                (v.apparent, Some(*v))
            }
            None => (bodies.iter().find(|v| v.body().name() == c[0]).unwrap().sighting.apparent, None),
        };
        let (ra, dec) = (frame.npb * apparent).to_spherical();
        let d_ra =
            (ra - num(10).to_radians() + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        ra_offsets.push(d_ra * dec.cos());
        let mut note = |slot: usize, err: f64| {
            if err.abs() > worst[slot].0 {
                worst[slot] = (err.abs(), what.clone());
            }
        };
        note(0, (dec - num(11).to_radians()) / ARCSEC);
        if let Some(v) = moon {
            let planet = bodies.iter().find(|b| b.body() == v.moon.planet()).unwrap();
            let separation = v.apparent.angle_to(planet.sighting.apparent) / ARCSEC;
            note(1, separation - num(13));
            if num(12).is_finite() {
                note(2, v.seen_magnitude() - num(12));
            }
            let inside = separation < planet.angular_radius / ARCSEC;
            match c[14] {
                "u" => assert!(v.sunlit < 0.05, "{what}: in the umbra, sunlit {}", v.sunlit),
                "p" => assert!(v.sunlit < 1.0, "{what}: in the penumbra"),
                "O" => assert!(!v.in_front && inside, "{what}: hidden behind its planet"),
                "/" => assert!(v.in_front && inside, "{what}: in front of its planet"),
                "*" => assert!(v.sunlit > 0.95 && !inside, "{what}: in the clear, sunlit {}", v.sunlit),
                _ => {}
            }
        }
        checked += 1;
    }
    let mean = ra_offsets.iter().sum::<f64>() / ra_offsets.len() as f64;
    let spread = ra_offsets.iter().map(|d| (d - mean).abs()).fold(0.0, f64::max) / ARCSEC;
    eprintln!("moons against Horizons: RA offset {:.4}″, spread {spread:.4}″, worst {worst:?}", mean / ARCSEC);
    assert_eq!(checked, 220);
    // Absolute places as for the planets above; the moons' places relative
    // to their planets, which is what is drawn, much more tightly.
    assert!((mean / ARCSEC - 0.05).abs() < 0.01 && spread < POSITION / ARCSEC, "{mean} {spread}");
    assert!(worst[0].0 < POSITION / ARCSEC, "declination: {:?}", worst[0]);
    assert!(worst[1].0 < 0.002, "separation from the planet: {:?}", worst[1]);
    assert!(worst[2].0 < 0.005, "magnitude: {:?}", worst[2]);
}
