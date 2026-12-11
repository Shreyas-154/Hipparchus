// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Sun, Moon and planets for Hipparchus, from the JPL DE440 ephemeris.
//!
//! [`Spk`] reads the ephemeris file as JPL publishes it, from a data pack,
//! never from the network, and gives positions relative to the
//! solar-system barycentre. `sky-core` turns those into apparent places
//! ([`sky_core::SkyFrame::sight`]); this crate adds sizes, magnitudes and
//! phases, and gathers it all for drawing ([`solar_system`]). Comets and
//! asteroids from orbital elements come later.

pub mod moons;
pub mod physical;
pub mod rotation;
pub mod spk;
pub mod view;

pub use moons::{MOONS_FILE, MoonEphemeris, MoonView, centre_planets, moon_views};
pub use rotation::{Orientation, map_orientation, orientation, polar_ratio};
pub use sky_core::Moon;
pub use spk::{Spk, SpkError};
pub use view::{BodyView, solar_system, view};

/// The ephemeris file in the sky-data folder: DE440, 1849 to 2150.
pub const EPHEMERIS_FILE: &str = "de440s.bsp";
