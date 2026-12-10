// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Each body as the renderer and the readout need it: where it is seen,
//! how big, how bright, how lit, and from which side.

use crate::physical::{equatorial_radius_km, magnitude};
use sky_core::astrometry::AU_KM;
use sky_core::{Body, Ephemeris, Sighting, SkyFrame, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct BodyView {
    pub sighting: Sighting,
    /// Apparent direction in the local sky (east-north-up), before
    /// refraction. Discs are drawn around this and refracted per pixel, so
    /// the Sun and Moon flatten near the horizon as they really do.
    pub topocentric: Vec3,
    /// Where the centre is seen (ENU), refraction included.
    pub observed: Vec3,
    /// Angular radius, radians.
    pub angular_radius: f64,
    /// Visual magnitude (Saturn with its rings).
    pub magnitude: f64,
    /// False when the phase angle is outside the range the magnitude
    /// formula was fitted to.
    pub magnitude_known: bool,
    /// Unit vector from the body toward the Sun in the local frame, for
    /// shading the phase. Zero for the Sun.
    pub toward_sun: Vec3,
}

impl BodyView {
    pub fn body(&self) -> Body {
        self.sighting.body
    }
}

/// One body, or None if the ephemeris does not cover the date.
pub fn view(frame: &SkyFrame, ephemeris: &dyn Ephemeris, body: Body) -> Option<BodyView> {
    let sighting = frame.sight(ephemeris, body)?;
    let topocentric = frame.icrs_to_enu * sighting.apparent;
    let distance_km = sighting.distance() * AU_KM;
    let (magnitude, magnitude_known) = magnitude(&sighting, frame.times.tdb, true);
    let toward_sun =
        if body == Body::Sun { Vec3::default() } else { frame.icrs_to_enu * (-sighting.from_sun).normalize() };
    Some(BodyView {
        sighting,
        topocentric,
        observed: frame.refraction.refract(topocentric),
        angular_radius: (equatorial_radius_km(body) / distance_km).clamp(-1.0, 1.0).asin(),
        magnitude,
        magnitude_known,
        toward_sun,
    })
}

/// Every body in the sky, Sun first; empty when the ephemeris does not
/// cover the date.
pub fn solar_system(frame: &SkyFrame, ephemeris: &dyn Ephemeris) -> Vec<BodyView> {
    Body::IN_THE_SKY.iter().filter_map(|&b| view(frame, ephemeris, b)).collect()
}
