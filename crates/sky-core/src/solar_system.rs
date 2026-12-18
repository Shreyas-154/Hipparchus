// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Sun, Moon and planets as seen from the observer: which bodies there
//! are, where an ephemeris says they are, and the light-time correction
//! that turns that into the direction their light arrives from.

use crate::astrometry::{AU_KM, C_AU_PER_DAY};
use crate::frames::SkyFrame;
use crate::math::Vec3;

/// The bodies of the solar system Hipparchus knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Body {
    Sun,
    Moon,
    Mercury,
    Venus,
    Earth,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
    /// The dwarf planet: far too faint for the eye (about magnitude 14),
    /// but photographed by many with a telescope.
    Pluto,
}

impl Body {
    /// Everything that can be seen in the sky (all but the Earth).
    pub const IN_THE_SKY: [Body; 10] = [
        Body::Sun,
        Body::Moon,
        Body::Mercury,
        Body::Venus,
        Body::Mars,
        Body::Jupiter,
        Body::Saturn,
        Body::Uranus,
        Body::Neptune,
        Body::Pluto,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Body::Sun => "Sun",
            Body::Moon => "Moon",
            Body::Mercury => "Mercury",
            Body::Venus => "Venus",
            Body::Earth => "Earth",
            Body::Mars => "Mars",
            Body::Jupiter => "Jupiter",
            Body::Saturn => "Saturn",
            Body::Uranus => "Uranus",
            Body::Neptune => "Neptune",
            Body::Pluto => "Pluto",
        }
    }

    /// The body with this English name, ignoring case.
    pub fn from_name(name: &str) -> Option<Body> {
        let name = name.trim();
        [Body::Earth].into_iter().chain(Body::IN_THE_SKY).find(|b| b.name().eq_ignore_ascii_case(name))
    }
}

/// A source of positions for the bodies: the JPL ephemeris.
pub trait Ephemeris {
    /// Position (km) and velocity (km/s) relative to the solar-system
    /// barycentre, ICRS axes, at a Julian date of TDB. None outside the
    /// dates the ephemeris covers.
    fn barycentric(&self, body: Body, jd_tdb: f64) -> Option<(Vec3, Vec3)>;
}

/// A body as seen from the observer at one instant, before refraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sighting {
    pub body: Body,
    /// Where the body was when the light now arriving left it, from the
    /// observer: AU, ICRS axes. Its length is the light-time distance.
    pub geometric: Vec3,
    /// The same moment's position relative to the Sun, AU (zero for the Sun).
    pub from_sun: Vec3,
    /// Unit vector: the direction the light arrives from, after light
    /// bending and aberration, in ICRS axes.
    pub apparent: Vec3,
}

impl Sighting {
    /// Distance from the observer when the light left, AU.
    pub fn distance(&self) -> f64 {
        self.geometric.length()
    }

    /// Unit vector from the observer to the body, without light bending
    /// and aberration.
    pub fn astrometric(&self) -> Vec3 {
        self.geometric.normalize()
    }

    /// Sun-body-observer angle, radians: 0 when fully lit, π when the lit
    /// side faces away. Zero for the Sun.
    pub fn phase_angle(&self) -> f64 {
        if self.from_sun.length() == 0.0 { 0.0 } else { (-self.from_sun).angle_to(-self.geometric) }
    }

    /// Fraction of the disc that is lit, as seen by the observer.
    pub fn illuminated(&self) -> f64 {
        (1.0 + self.phase_angle().cos()) / 2.0
    }
}

impl SkyFrame {
    /// Where `body` is seen, corrected for the time its light takes to
    /// arrive (1.3 s from the Moon, up to 7 hours from Pluto). None if the
    /// ephemeris does not cover the date.
    pub fn sight(&self, ephemeris: &dyn Ephemeris, body: Body) -> Option<Sighting> {
        let observer = self.astrometry.position;
        let au = |v: Vec3| v * (1.0 / AU_KM);
        // Three passes take the light time to well under a microsecond.
        let mut light_days = 0.0;
        let mut position = Vec3::default();
        for _ in 0..3 {
            position = au(ephemeris.barycentric(body, self.times.tdb - light_days)?.0);
            light_days = (position - observer).length() / C_AU_PER_DAY;
        }
        let geometric = position - observer;
        let from_sun = if body == Body::Sun { Vec3::default() } else { position - self.astrometry.sun };
        let apparent = self.astrometry.apparent_body(geometric.normalize(), (body != Body::Sun).then_some(from_sun));
        Some(Sighting { body, geometric, from_sun, apparent })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for b in Body::IN_THE_SKY {
            assert_eq!(Body::from_name(&b.name().to_uppercase()), Some(b));
        }
        assert_eq!(Body::from_name(" earth "), Some(Body::Earth));
        assert_eq!(Body::from_name("pluto"), Some(Body::Pluto));
        assert_eq!(Body::from_name("Vulcan"), None);
    }

    #[test]
    fn phase_from_geometry() {
        let mut s = Sighting {
            body: Body::Moon,
            geometric: Vec3::new(0.0, 0.0026, 0.0),
            from_sun: Vec3::new(1.0, 0.0026, 0.0),
            apparent: Vec3::new(0.0, 1.0, 0.0),
        };
        // The Sun and the observer at right angles from the body: half lit.
        assert!((s.illuminated() - 0.5).abs() < 0.01, "{}", s.illuminated());
        // Sun behind the observer: full.
        s.from_sun = Vec3::new(0.0, 1.0026, 0.0);
        assert!((s.illuminated() - 1.0).abs() < 1e-12);
        // Sun behind the body: new.
        s.from_sun = Vec3::new(0.0, -0.9974, 0.0);
        assert!(s.illuminated() < 1e-12);
    }
}
