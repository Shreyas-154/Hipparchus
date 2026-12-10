// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! From a star's catalogue place to the direction its light arrives from:
//! annual parallax, the bending of light by the Sun, and aberration.
//!
//! The steps follow the IERS Conventions and the Explanatory Supplement to
//! the Astronomical Almanac: the *astrometric* direction is where the star
//! is as seen from the observer (proper motion and parallax applied); the
//! *apparent* direction adds the Sun's gravitational bending and the
//! aberration caused by the observer's velocity, both in ICRS axes. Earth
//! orientation and refraction come after, in [`crate::frames`] and
//! [`crate::refraction`].

use crate::math::{Mat3, Vec3};
use crate::solar_system::{Body, Ephemeris};
use crate::time::{DAYS_PER_JULIAN_CENTURY, J2000, SECONDS_PER_DAY};
use std::f64::consts::TAU;

/// The astronomical unit, km (IAU 2012).
pub const AU_KM: f64 = 149_597_870.7;
/// Speed of light, km/s.
pub const C_KM_S: f64 = 299_792.458;
/// Speed of light, AU per day.
pub const C_AU_PER_DAY: f64 = C_KM_S * SECONDS_PER_DAY / AU_KM;
/// Heliocentric gravitational constant GM☉, km³/s² (IAU 2015, TDB).
const SUN_GM: f64 = 1.327_124_400_41e11;
/// The Sun's Schwarzschild radius 2GM/c², in AU.
const SUN_SCHWARZSCHILD_AU: f64 = 2.0 * SUN_GM / (C_KM_S * C_KM_S) / AU_KM;
/// Obliquity of the ecliptic at J2000 (IAU 2006), radians.
const OBLIQUITY_J2000: f64 = 84_381.406 / 3600.0 * TAU / 360.0;

/// Mean orbital elements of the Earth-Moon barycentre, as (value at J2000,
/// change per Julian century), from E. M. Standish, "Keplerian Elements
/// for Approximate Positions of the Major Planets" (JPL), table 1, fitted
/// to 1800–2050. Angles in degrees, referred to the J2000 ecliptic.
mod elements {
    pub const SEMI_MAJOR_AXIS: (f64, f64) = (1.000_002_61, 0.000_005_62);
    pub const ECCENTRICITY: (f64, f64) = (0.016_711_23, -0.000_043_92);
    pub const INCLINATION: (f64, f64) = (-0.000_015_31, -0.012_946_68);
    pub const MEAN_LONGITUDE: (f64, f64) = (100.464_571_66, 35_999.372_449_81);
    pub const PERIHELION_LONGITUDE: (f64, f64) = (102.937_681_93, 0.323_273_64);
    // The ascending node is undefined for an orbit in the reference plane;
    // the table gives zero.
}

/// Position (AU) and velocity (AU per day) of the Earth-Moon barycentre
/// relative to the Sun, in ICRS axes, from mean Keplerian elements.
///
/// The stand-in when no ephemeris covers the date. Compared with ERFA's
/// `epv00`, the velocity stays within 30 m/s of the Earth's barycentric
/// velocity from 1600 to 2400 (0.02″ of aberration) and the position
/// within 2 × 10⁻⁴ AU (a ten-thousandth of any parallax).
pub fn earth_orbit(jd_tdb: f64) -> (Vec3, Vec3) {
    use elements::*;
    let t = (jd_tdb - J2000) / DAYS_PER_JULIAN_CENTURY;
    let at = |(v, rate): (f64, f64)| v + rate * t;
    let a = at(SEMI_MAJOR_AXIS);
    let e = at(ECCENTRICITY);
    let inclination = at(INCLINATION).to_radians();
    let perihelion = at(PERIHELION_LONGITUDE).to_radians();
    let mean_anomaly = (at(MEAN_LONGITUDE).to_radians() - perihelion + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;

    // Kepler's equation by Newton's method; e is small, so three or four
    // steps reach full precision.
    let mut ecc_anomaly = mean_anomaly + e * mean_anomaly.sin();
    for _ in 0..6 {
        ecc_anomaly -= (ecc_anomaly - e * ecc_anomaly.sin() - mean_anomaly) / (1.0 - e * ecc_anomaly.cos());
    }
    let (sin_e, cos_e) = ecc_anomaly.sin_cos();
    let mean_motion = MEAN_LONGITUDE.1.to_radians() / DAYS_PER_JULIAN_CENTURY; // rad/day
    let rate = mean_motion / (1.0 - e * cos_e);
    let b = a * (1.0 - e * e).sqrt();
    let in_plane = Vec3::new(a * (cos_e - e), b * sin_e, 0.0);
    let in_plane_velocity = Vec3::new(-a * sin_e * rate, b * cos_e * rate, 0.0);

    // Orbit plane → J2000 ecliptic (node at zero) → equator.
    let to_icrs = Mat3::rot_x(-OBLIQUITY_J2000) * Mat3::rot_x(-inclination) * Mat3::rot_z(-perihelion);
    (to_icrs * in_plane, to_icrs * in_plane_velocity)
}

/// Where the Earth and the Sun are, relative to the solar-system
/// barycentre, in ICRS axes: AU and AU per day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarthState {
    pub position: Vec3,
    pub velocity: Vec3,
    pub sun: Vec3,
}

impl EarthState {
    /// From mean orbital elements, with the Sun at the barycentre: good to
    /// 0.02″ in aberration, used when no ephemeris covers the date.
    pub fn approximate(jd_tdb: f64) -> Self {
        let (position, velocity) = earth_orbit(jd_tdb);
        Self { position, velocity, sun: Vec3::default() }
    }

    /// From an ephemeris, or None outside its dates.
    pub fn from_ephemeris(ephemeris: &dyn Ephemeris, jd_tdb: f64) -> Option<Self> {
        let (earth, earth_velocity) = ephemeris.barycentric(Body::Earth, jd_tdb)?;
        let (sun, _) = ephemeris.barycentric(Body::Sun, jd_tdb)?;
        Some(Self {
            position: earth * (1.0 / AU_KM),
            velocity: earth_velocity * (SECONDS_PER_DAY / AU_KM),
            sun: sun * (1.0 / AU_KM),
        })
    }
}

/// Everything that turns an astrometric direction into an apparent one,
/// for one instant and place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Astrometry {
    /// The observer's position relative to the solar-system barycentre,
    /// AU, ICRS axes: where parallax is measured from. (Without an
    /// ephemeris, relative to the Sun instead, which moves even the nearest
    /// star by less than 0.01″.)
    pub position: Vec3,
    /// The observer's velocity as a fraction of the speed of light, ICRS
    /// axes: the Earth's orbit plus its rotation.
    pub velocity: Vec3,
    /// √(1 − v²/c²), the reciprocal of the Lorentz factor.
    pub inv_lorentz: f64,
    /// The Sun's position relative to the barycentre, AU.
    pub sun: Vec3,
    /// Unit vector from the Sun to the observer.
    pub from_sun: Vec3,
    /// How far the Sun's gravity bends light from a star 90° away, radians
    /// (about 4 milliarcseconds). Grows to 1.75″ at the Sun's edge.
    pub bending: f64,
}

impl Astrometry {
    /// No parallax, bending or aberration: directions pass through.
    pub const NONE: Self = Self {
        position: Vec3::new(0.0, 0.0, 0.0),
        velocity: Vec3::new(0.0, 0.0, 0.0),
        inv_lorentz: 1.0,
        sun: Vec3::new(0.0, 0.0, 0.0),
        from_sun: Vec3::new(1.0, 0.0, 0.0),
        bending: 0.0,
    };

    /// `observer_km` and `observer_km_s` are the observer's position and
    /// velocity relative to the Earth's centre, in ICRS axes.
    pub fn new(earth: &EarthState, observer_km: Vec3, observer_km_s: Vec3) -> Self {
        let position = earth.position + observer_km * (1.0 / AU_KM);
        let velocity = earth.velocity * (1.0 / C_AU_PER_DAY) + observer_km_s * (1.0 / C_KM_S);
        let from_sun = position - earth.sun;
        let distance = from_sun.length();
        Self {
            position,
            velocity,
            inv_lorentz: (1.0 - velocity.dot(velocity)).sqrt(),
            sun: earth.sun,
            from_sun: from_sun * (1.0 / distance),
            bending: SUN_SCHWARZSCHILD_AU / distance,
        }
    }

    /// The direction from the observer to a star that lies along `dir`
    /// from the barycentre, `parallax` radians away (annual parallax).
    pub fn parallax(&self, dir: Vec3, parallax: f64) -> Vec3 {
        (dir - self.position * parallax).normalize()
    }

    /// Apparent direction of a star's astrometric direction: bent by the
    /// Sun's gravity, then shifted by aberration.
    pub fn apparent(&self, astrometric: Vec3) -> Vec3 {
        self.aberrate(self.bend(astrometric, astrometric))
    }

    /// Apparent direction of a body in the solar system, whose light left
    /// it from `from_sun` (a vector from the Sun, any length). For the Sun
    /// itself, pass `None`: there is no bending.
    pub fn apparent_body(&self, astrometric: Vec3, from_sun: Option<Vec3>) -> Vec3 {
        match from_sun {
            Some(q) if q.length() > 0.0 => self.aberrate(self.bend(astrometric, q.normalize())),
            _ => self.aberrate(astrometric),
        }
    }

    /// Light passing the Sun is bent away from it (general relativity, to
    /// first order). `p` is the direction from the observer to the source,
    /// `q` from the Sun to the source; for a star they are the same, and the
    /// shift is `bending · cot(θ/2)` at elongation θ. The correction is
    /// perpendicular to `p` to first order, so `p` stays a unit vector.
    fn bend(&self, p: Vec3, q: Vec3) -> Vec3 {
        let e = self.from_sun;
        // Within 0.08° of the Sun's centre the formula diverges; the Sun
        // hides those sources anyway, so the effect is capped there.
        p + (e * p.dot(q) - q * e.dot(p)) * (self.bending / (1.0 + q.dot(e)).max(1e-6))
    }

    /// Relativistic aberration: the Lorentz transformation of a light ray's
    /// direction into the frame of an observer moving with `velocity`.
    fn aberrate(&self, p: Vec3) -> Vec3 {
        let v = self.velocity;
        let pv = p.dot(v);
        (p * self.inv_lorentz + v * (1.0 + pv / (1.0 + self.inv_lorentz))).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earth::ARCSEC;

    #[test]
    fn earth_orbit_is_about_one_au_at_thirty_km_s() {
        // Perihelion in early January, aphelion in early July.
        let (p, v) = earth_orbit(2_461_044.5); // 2026-01-04
        assert!((p.length() - 0.9833).abs() < 2e-4, "{}", p.length());
        let km_s = v.length() * AU_KM / SECONDS_PER_DAY;
        assert!((km_s - 30.29).abs() < 0.05, "{km_s}");
        let (p, _) = earth_orbit(2_461_225.5); // 2026-07-04
        assert!((p.length() - 1.0167).abs() < 2e-4, "{}", p.length());
        // The orbit lies in the ecliptic, to the few thousandths of a degree
        // it has drifted from the J2000 plane.
        let pole = Vec3::new(0.0, -OBLIQUITY_J2000.sin(), OBLIQUITY_J2000.cos());
        assert!(p.normalize().dot(pole).abs() < 1e-4);
    }

    #[test]
    fn velocity_is_the_derivative_of_position() {
        let jd = 2_460_000.3;
        let h = 0.01;
        let (a, _) = earth_orbit(jd - h);
        let (b, _) = earth_orbit(jd + h);
        let (_, v) = earth_orbit(jd);
        let numeric = (b - a) * (1.0 / (2.0 * h));
        // The slow drift of the other elements is left out of the velocity:
        // a few millimetres per second.
        assert!((numeric - v).length() < 2e-6 * v.length(), "{numeric:?} vs {v:?}");
    }

    #[test]
    fn aberration_reaches_twenty_arcseconds_at_right_angles() {
        let a = Astrometry::new(&EarthState::approximate(2_451_545.0), Vec3::default(), Vec3::default());
        // A star 90° from the direction of motion moves by v/c, about 20.5″
        // (20.8″ in January, when the Earth is nearest the Sun and fastest).
        let v = a.velocity.normalize();
        let side = v.cross(Vec3::new(0.0, 0.0, 1.0)).normalize();
        let shift = side.angle_to(a.apparent(side)) / ARCSEC;
        assert!((shift - a.velocity.length() / ARCSEC).abs() < 1e-3, "{shift}");
        assert!((20.0..21.0).contains(&shift), "{shift}");
        // Toward the direction of motion, nothing moves.
        assert!(v.angle_to(a.aberrate(v)) < 1e-12);
        // And the shift is toward the direction of motion.
        assert!(a.aberrate(side).dot(v) > 0.0);
    }

    #[test]
    fn light_bends_away_from_the_sun() {
        let a = Astrometry::new(&EarthState::approximate(2_451_545.0), Vec3::default(), Vec3::default());
        let to_sun = -a.from_sun;
        // A star at the Sun's edge: the classic 1.75″ (a little more in
        // January, when the Sun is nearer).
        let axis = to_sun.cross(Vec3::new(0.0, 0.0, 1.0)).normalize();
        let angle = 0.2666f64.to_radians();
        let star = to_sun * angle.cos() + axis.cross(to_sun) * angle.sin();
        let bent = a.bend(star, star);
        let shift = star.angle_to(bent) / ARCSEC;
        assert!((shift - a.bending / (angle / 2.0).tan() / ARCSEC).abs() < 1e-4, "{shift}");
        assert!((1.74..1.80).contains(&shift), "{shift}");
        assert!(bent.angle_to(to_sun) > star.angle_to(to_sun), "away from the Sun");
        // 90° away: about 4 milliarcseconds.
        let side = axis;
        let shift = side.angle_to(a.bend(side, side)) / ARCSEC;
        assert!((shift - 0.004).abs() < 0.0005, "{shift}");
    }

    #[test]
    fn parallax_moves_a_star_toward_the_sun_side() {
        let a = Astrometry::new(&EarthState::approximate(2_451_545.0), Vec3::default(), Vec3::default());
        let star = a.from_sun.cross(Vec3::new(0.0, 0.0, 1.0)).normalize();
        let plx = 0.768 * ARCSEC; // Proxima Centauri
        let seen = a.parallax(star, plx);
        let shift = star.angle_to(seen) / ARCSEC;
        assert!((shift - 0.768 * a.position.length()).abs() < 1e-3, "{shift}");
        // The observer is displaced from the Sun along from_sun, so the
        // star appears displaced the other way.
        assert!(seen.dot(a.from_sun) < 0.0);
    }

    #[test]
    fn none_changes_nothing() {
        let p = Vec3::from_spherical(1.0, 0.3);
        let n = Astrometry::NONE;
        assert!(n.apparent(n.parallax(p, 1e-6)).angle_to(p) < 1e-15);
    }
}
