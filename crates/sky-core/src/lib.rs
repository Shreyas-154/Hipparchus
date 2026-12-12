// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Astronomy maths for Hipparchus: time scales and calendars, Earth
//! orientation, apparent places of stars and of the Sun, Moon and
//! planets, the constellation boundaries, refraction, the scattering of
//! light by the air, how dark the observer's sky is, coordinate frames,
//! star colours. No files, no graphics and no other crates, so all of it
//! can be tested on its own.

pub mod astrometry;
pub mod color;
pub mod constellations;
pub mod earth;
pub mod frames;
pub mod math;
mod nutation_series;
pub mod refraction;
pub mod satellites;
pub mod scattering;
pub mod sky_quality;
pub mod solar_system;
pub mod time;

pub use astrometry::Astrometry;
pub use frames::{Observer, SkyFrame};
pub use math::{Mat3, Vec3};
pub use refraction::{Atmosphere, Refraction};
pub use satellites::Moon;
pub use solar_system::{Body, Ephemeris, Sighting};
