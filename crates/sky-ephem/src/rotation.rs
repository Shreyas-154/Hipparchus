// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the Sun, Moon and planets are turned, for drawing their surfaces:
//! the direction of each one's north pole and the turn of its prime
//! meridian, and its shape.
//!
//! The rotation models are those of the IAU Working Group on Cartographic
//! Coordinates and Rotational Elements, 2015 report (B. A. Archinal et
//! al., Celestial Mechanics and Dynamical Astronomy 130:22, 2018), with the
//! numbers as NASA's NAIF gives them in its planetary constants kernel
//! pck00011.tpc: the pole's right ascension α0 and declination δ0 (ICRS)
//! and the angle W of the prime meridian along the equator from the
//! equator's ascending node on the ICRS equator, each a polynomial in time
//! plus periodic terms. The Moon's periodic terms are its physical
//! libration. Mercury's libration (0.01°) is left out. Jupiter, Saturn and
//! Uranus turn with their System III (radio) periods; Neptune with its
//! System II one.
//!
//! The checks are against JPL Horizons, which uses the same models
//! (tests/horizons.rs).

use sky_core::time::{DAYS_PER_JULIAN_CENTURY, J2000};
use sky_core::{Body, Vec3};

/// A body's axes in ICRS: `x` toward its prime meridian on its equator,
/// `y` toward 90° east longitude, `z` its north pole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orientation {
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

impl Orientation {
    /// The axes for a pole at right ascension `ra` and declination `dec`
    /// and a prime meridian `w` along the equator from the node, radians.
    pub fn from_elements(ra: f64, dec: f64, w: f64) -> Self {
        let z = Vec3::from_spherical(ra, dec);
        // The ascending node of the body's equator on the ICRS equator.
        let node = Vec3::new(-ra.sin(), ra.cos(), 0.0);
        let x = node * w.cos() + z.cross(node) * w.sin();
        Self { x, y: z.cross(x), z }
    }

    /// A direction in ICRS, in the body's own axes.
    pub fn to_body(&self, icrs: Vec3) -> Vec3 {
        Vec3::new(self.x.dot(icrs), self.y.dot(icrs), self.z.dot(icrs))
    }

    /// A direction in the body's own axes, in ICRS.
    pub fn to_icrs(&self, body: Vec3) -> Vec3 {
        self.x * body.x + self.y * body.y + self.z * body.z
    }
}

/// Polar radius over equatorial radius: 1 for a sphere, 0.935 for
/// Jupiter, 0.902 for Saturn.
pub fn polar_ratio(body: Body) -> f64 {
    let polar = match body {
        Body::Mercury => 2438.26,
        Body::Mars => 3376.20,
        Body::Earth => 6356.7519,
        Body::Jupiter => 66_854.0,
        Body::Saturn => 54_364.0,
        Body::Uranus => 24_973.0,
        Body::Neptune => 24_341.0,
        Body::Sun | Body::Moon | Body::Venus | Body::Pluto => return 1.0,
    };
    polar / crate::physical::equatorial_radius_km(body)
}

/// Sum of `coefficients[i] · f(angles[i])`, the angles in degrees.
fn series(coefficients: &[f64], angles: &[f64], f: fn(f64) -> f64) -> f64 {
    coefficients.iter().zip(angles).map(|(c, a)| c * f(a.to_radians())).sum()
}

/// Angles in degrees of the form `a + b T`.
fn angles<const N: usize>(terms: &[(f64, f64); N], t: f64) -> [f64; N] {
    terms.map(|(a, b)| a + b * t)
}

/// The Moon's libration arguments E1 to E13, degrees per Julian century.
const MOON_ANGLES: [(f64, f64); 13] = [
    (125.045, -1_935.536_452_5),
    (250.089, -3_871.072_905),
    (260.008, 475_263.332_872_5),
    (176.625, 487_269.629_985),
    (357.529, 35_999.050_957_5),
    (311.589, 964_468.499_31),
    (134.963, 477_198.869_325),
    (276.617, 12_006.300_765),
    (34.226, 63_863.513_242_5),
    (15.134, -5_806.609_357_5),
    (119.743, 131.840_64),
    (239.961, 6_003.150_382_5),
    (25.053, 473_327.796_42),
];
const MOON_RA: [f64; 13] = [-3.8787, -0.1204, 0.0700, -0.0172, 0.0, 0.0072, 0.0, 0.0, 0.0, -0.0052, 0.0, 0.0, 0.0043];
const MOON_DEC: [f64; 13] =
    [1.5419, 0.0239, -0.0278, 0.0068, 0.0, -0.0029, 0.0009, 0.0, 0.0, 0.0008, 0.0, 0.0, -0.0009];
const MOON_W: [f64; 13] =
    [3.5610, 0.1208, -0.0642, 0.0158, 0.0252, -0.0066, -0.0047, -0.0046, 0.0028, 0.0052, 0.0040, 0.0019, -0.0044];

/// Mars, the 2015 model's periodic terms: angles for the pole's right
/// ascension, its declination and the prime meridian, with their
/// amplitudes.
const MARS_RA_ANGLES: [(f64, f64); 5] = [
    (198.991_226, 19_139.481_998_5),
    (226.292_679, 38_280.851_128_1),
    (249.663_391, 57_420.725_159_3),
    (266.183_510, 76_560.636_795_0),
    (79.398_797, 0.504_261_5),
];
const MARS_RA: [f64; 5] = [0.000_068, 0.000_238, 0.000_052, 0.000_009, 0.419_057];
const MARS_DEC_ANGLES: [(f64, f64); 5] = [
    (122.433_576, 19_139.940_747_6),
    (43.058_401, 38_280.875_327_2),
    (57.663_379, 57_420.751_720_5),
    (79.476_401, 76_560.649_500_4),
    (166.325_722, 0.504_261_5),
];
const MARS_DEC: [f64; 5] = [0.000_051, 0.000_141, 0.000_031, 0.000_005, 1.591_274];
const MARS_W_ANGLES: [(f64, f64); 6] = [
    (129.071_773, 19_140.032_824_4),
    (36.352_167, 38_281.047_359_1),
    (56.668_646, 57_420.929_536_0),
    (67.364_003, 76_560.255_221_5),
    (104.792_680, 95_700.438_757_8),
    (95.391_654, 0.504_261_5),
];
const MARS_W: [f64; 6] = [0.000_145, 0.000_157, 0.000_040, 0.000_001, 0.000_001, 0.584_542];

/// Jupiter's angles Ja to Je, and their amplitudes in the pole.
const JUPITER_ANGLES: [(f64, f64); 5] = [
    (99.360_714, 4850.4046),
    (175.895_369, 1191.9605),
    (300.323_162, 262.5475),
    (114.012_305, 6070.2476),
    (49.511_251, 64.3000),
];
const JUPITER_RA: [f64; 5] = [0.000_117, 0.000_938, 0.001_432, 0.000_030, 0.002_150];
const JUPITER_DEC: [f64; 5] = [0.000_050, 0.000_404, 0.000_617, -0.000_013, 0.000_926];

/// The pole's right ascension and declination and the prime meridian's
/// angle, degrees, `d` days after J2000 (TDB). None for the Earth.
pub fn elements(body: Body, d: f64) -> Option<(f64, f64, f64)> {
    let t = d / DAYS_PER_JULIAN_CENTURY;
    Some(match body {
        Body::Earth => return None,
        Body::Sun => (286.13, 63.87, 84.176 + 14.184_4 * d),
        Body::Mercury => (281.0103 - 0.0328 * t, 61.4155 - 0.0049 * t, 329.5988 + 6.138_510_8 * d),
        Body::Venus => (272.76, 67.16, 160.20 - 1.481_368_8 * d),
        Body::Moon => {
            let e = angles(&MOON_ANGLES, t);
            (
                269.9949 + 0.0031 * t + series(&MOON_RA, &e, f64::sin),
                66.5392 + 0.0130 * t + series(&MOON_DEC, &e, f64::cos),
                38.3213 + 13.176_358_15 * d - 1.4e-12 * d * d + series(&MOON_W, &e, f64::sin),
            )
        }
        Body::Mars => (
            317.269_202 - 0.109_275_47 * t + series(&MARS_RA, &angles(&MARS_RA_ANGLES, t), f64::sin),
            54.432_516 - 0.058_271_05 * t + series(&MARS_DEC, &angles(&MARS_DEC_ANGLES, t), f64::cos),
            176.049_863 + 350.891_982_443_297 * d + series(&MARS_W, &angles(&MARS_W_ANGLES, t), f64::sin),
        ),
        Body::Jupiter => {
            let j = angles(&JUPITER_ANGLES, t);
            (
                268.056_595 - 0.006_499 * t + series(&JUPITER_RA, &j, f64::sin),
                64.495_303 + 0.002_413 * t + series(&JUPITER_DEC, &j, f64::cos),
                284.95 + 870.536 * d,
            )
        }
        Body::Saturn => (40.589 - 0.036 * t, 83.537 - 0.004 * t, 38.90 + 810.793_902_4 * d),
        Body::Uranus => (257.311, -15.175, 203.81 - 501.160_092_8 * d),
        Body::Neptune => {
            let n = (357.85 + 52.316 * t).to_radians();
            (299.36 + 0.70 * n.sin(), 43.46 - 0.51 * n.cos(), 249.978 + 541.139_775_7 * d - 0.48 * n.sin())
        }
        Body::Pluto => (132.993, -6.163, 302.695 + 56.362_522_5 * d),
    })
}

/// How `body` is turned at `jd_tdb` (a Julian date of TDB). For a body
/// seen across a distance, pass the time its light left it. None for the
/// Earth.
pub fn orientation(body: Body, jd_tdb: f64) -> Option<Orientation> {
    let (ra, dec, w) = elements(body, jd_tdb - J2000)?;
    Some(Orientation::from_elements(ra.to_radians(), dec.to_radians(), w.rem_euclid(360.0).to_radians()))
}

/// Jupiter's Great Red Spot: System II west longitude 91.0° on 2026
/// June 1, drifting 1.75° a month to higher longitude, as in Sky &
/// Telescope's transit times from JUPOS measurements. Its real place
/// wanders a few degrees about this, and the drift changes over the years.
const GRS_EPOCH_JD: f64 = 2_461_192.5;
const GRS_LONGITUDE: f64 = 91.0;
/// 1.75° a month of 30.4375 days, a twelfth of a Julian year.
const GRS_DRIFT_PER_DAY: f64 = 1.75 / 30.4375;

/// The Great Red Spot's System II west longitude at `jd`, degrees.
pub fn great_red_spot_longitude(jd: f64) -> f64 {
    (GRS_LONGITUDE + GRS_DRIFT_PER_DAY * (jd - GRS_EPOCH_JD)).rem_euclid(360.0)
}

/// Jupiter's System II prime meridian, degrees: the rotation of the
/// clouds outside the equatorial zone, by which observers time the Great
/// Red Spot (IAU, as in the Explanatory Supplement).
fn jupiter_system_ii(d: f64) -> f64 {
    43.3 + 870.270 * d
}

/// The frame a body's surface map is drawn in. For most, the body's own.
/// Jupiter's clouds drift against its interior's rotation, so its map,
/// centred on the Great Red Spot, turns with System II and is placed so
/// the spot is at its longitude of the day.
pub fn map_orientation(body: Body, jd_tdb: f64) -> Option<Orientation> {
    if body != Body::Jupiter {
        return orientation(body, jd_tdb);
    }
    let d = jd_tdb - J2000;
    let (ra, dec, _) = elements(body, d)?;
    let w = jupiter_system_ii(d) - great_red_spot_longitude(jd_tdb);
    Some(Orientation::from_elements(ra.to_radians(), dec.to_radians(), w.rem_euclid(360.0).to_radians()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_are_right_handed_and_unit() {
        for body in Body::IN_THE_SKY {
            let o = orientation(body, J2000 + 9000.5).unwrap();
            for (a, b) in [(o.x, o.y), (o.y, o.z), (o.z, o.x)] {
                assert!(a.dot(b).abs() < 1e-12 && (a.length() - 1.0).abs() < 1e-12, "{body:?}");
            }
            assert!((o.x.cross(o.y) - o.z).length() < 1e-12);
            let v = Vec3::new(0.3, -0.5, 0.81).normalize();
            assert!((o.to_icrs(o.to_body(v)) - v).length() < 1e-12);
        }
        assert!(orientation(Body::Earth, J2000).is_none());
    }

    #[test]
    fn the_node_and_prime_meridian() {
        // W = 0: the prime meridian lies at the node, 90° east of the pole's
        // right ascension, on the ICRS equator.
        let o = Orientation::from_elements(0.0, 60f64.to_radians(), 0.0);
        assert!((o.x - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-12);
        // A quarter turn later, the prime meridian is where y was.
        let q = Orientation::from_elements(0.0, 60f64.to_radians(), std::f64::consts::FRAC_PI_2);
        assert!((q.x - o.y).length() < 1e-12);
    }

    #[test]
    fn jupiters_map_puts_the_red_spot_at_its_longitude() {
        let jd = 2_461_384.5;
        let d = jd - J2000;
        let map = map_orientation(Body::Jupiter, jd).unwrap();
        let (ra, dec, _) = elements(Body::Jupiter, d).unwrap();
        let system_ii =
            Orientation::from_elements(ra.to_radians(), dec.to_radians(), jupiter_system_ii(d).to_radians());
        // The map's centre (its x axis) in System II, as a west longitude.
        let b = system_ii.to_body(map.x);
        let west = (-b.y.atan2(b.x).to_degrees()).rem_euclid(360.0);
        assert!((west - great_red_spot_longitude(jd)).abs() < 1e-9, "{west}");
        assert!((great_red_spot_longitude(GRS_EPOCH_JD) - 91.0).abs() < 1e-12);
        assert!((great_red_spot_longitude(GRS_EPOCH_JD + 365.25) - (91.0 + 21.0)).abs() < 1e-9);
        // The other bodies' maps turn with the bodies themselves.
        assert_eq!(map_orientation(Body::Moon, jd), orientation(Body::Moon, jd));
    }

    #[test]
    fn shapes() {
        assert_eq!(polar_ratio(Body::Moon), 1.0);
        assert!((polar_ratio(Body::Jupiter) - 0.935).abs() < 0.001);
        assert!((polar_ratio(Body::Saturn) - 0.902).abs() < 0.001);
    }
}
