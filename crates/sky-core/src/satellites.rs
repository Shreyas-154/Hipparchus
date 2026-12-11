// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The major moons of Jupiter, Saturn, Uranus and Neptune: who they are,
//! whose they are, how big and how bright. Their positions are in
//! `sky-ephem`. Sizes are the IAU's mean radii (Archinal and others 2018);
//! brightness is the absolute magnitude V(1,0), as JPL Horizons gives it.

use crate::Body;

/// A major moon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Moon {
    Io,
    Europa,
    Ganymede,
    Callisto,
    Mimas,
    Enceladus,
    Tethys,
    Dione,
    Rhea,
    Titan,
    Hyperion,
    Iapetus,
    Miranda,
    Ariel,
    Umbriel,
    Titania,
    Oberon,
    Triton,
}

impl Moon {
    pub const ALL: [Moon; 18] = [
        Moon::Io,
        Moon::Europa,
        Moon::Ganymede,
        Moon::Callisto,
        Moon::Mimas,
        Moon::Enceladus,
        Moon::Tethys,
        Moon::Dione,
        Moon::Rhea,
        Moon::Titan,
        Moon::Hyperion,
        Moon::Iapetus,
        Moon::Miranda,
        Moon::Ariel,
        Moon::Umbriel,
        Moon::Titania,
        Moon::Oberon,
        Moon::Triton,
    ];

    /// NAIF code, the planet, the name, the IAU mean radius (km) and the
    /// absolute magnitude V(1,0).
    fn facts(self) -> (u32, Body, &'static str, f64, f64) {
        match self {
            Moon::Io => (501, Body::Jupiter, "Io", 1821.49, -1.68),
            Moon::Europa => (502, Body::Jupiter, "Europa", 1560.80, -1.41),
            Moon::Ganymede => (503, Body::Jupiter, "Ganymede", 2631.20, -2.09),
            Moon::Callisto => (504, Body::Jupiter, "Callisto", 2410.30, -1.05),
            Moon::Mimas => (601, Body::Saturn, "Mimas", 198.20, 3.30),
            Moon::Enceladus => (602, Body::Saturn, "Enceladus", 252.10, 2.10),
            Moon::Tethys => (603, Body::Saturn, "Tethys", 531.10, 0.60),
            Moon::Dione => (604, Body::Saturn, "Dione", 561.40, 0.80),
            Moon::Rhea => (605, Body::Saturn, "Rhea", 763.50, 0.10),
            Moon::Titan => (606, Body::Saturn, "Titan", 2574.76, -1.28),
            Moon::Hyperion => (607, Body::Saturn, "Hyperion", 135.00, 4.63),
            Moon::Iapetus => (608, Body::Saturn, "Iapetus", 734.30, 1.50),
            Moon::Miranda => (705, Body::Uranus, "Miranda", 235.8, 3.60),
            Moon::Ariel => (701, Body::Uranus, "Ariel", 578.9, 1.45),
            Moon::Umbriel => (702, Body::Uranus, "Umbriel", 584.7, 2.10),
            Moon::Titania => (703, Body::Uranus, "Titania", 788.9, 1.02),
            Moon::Oberon => (704, Body::Uranus, "Oberon", 761.4, 1.23),
            Moon::Triton => (801, Body::Neptune, "Triton", 1352.60, -1.24),
        }
    }

    pub fn naif(self) -> u32 {
        self.facts().0
    }

    pub fn planet(self) -> Body {
        self.facts().1
    }

    pub fn name(self) -> &'static str {
        self.facts().2
    }

    pub fn radius_km(self) -> f64 {
        self.facts().3
    }

    pub fn absolute_magnitude(self) -> f64 {
        self.facts().4
    }

    /// How much fainter it is at a phase angle of `alpha` degrees than
    /// full: the Galilean moons' laws, as JPL Horizons applies them (valid to
    /// the 12° Jupiter reaches); none for the others, as in Horizons.
    pub fn phase_law(self, alpha: f64) -> f64 {
        match self {
            Moon::Io => 0.046 * alpha - 0.0010 * alpha * alpha,
            Moon::Europa => 0.0312 * alpha - 0.00125 * alpha * alpha,
            Moon::Ganymede => 0.0323 * alpha - 0.00066 * alpha * alpha,
            Moon::Callisto => 0.078 * alpha - 0.00274 * alpha * alpha,
            _ => 0.0,
        }
    }

    pub fn from_name(name: &str) -> Option<Moon> {
        Moon::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(name.trim()))
    }

    /// Its colour as drawn, linear RGB with the brightest channel at 1: Io
    /// sulphur-yellow, Titan's haze orange, Callisto dark, the icy moons
    /// near white.
    pub fn tint(self) -> [f32; 3] {
        match self {
            Moon::Io => [1.0, 0.88, 0.58],
            Moon::Europa => [1.0, 0.95, 0.86],
            Moon::Ganymede => [0.97, 0.93, 0.86],
            Moon::Callisto => [0.92, 0.84, 0.74],
            Moon::Titan => [1.0, 0.76, 0.42],
            Moon::Hyperion | Moon::Iapetus => [0.96, 0.90, 0.82],
            Moon::Triton => [1.0, 0.95, 0.92],
            _ => [0.97, 0.97, 0.96],
        }
    }
}
