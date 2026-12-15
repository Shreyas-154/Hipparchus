// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Observation planning: the night ahead and what is worth seeing in it.
//!
//! [`plan`] finds tonight (sunset, the twilights, the dark hours, sunrise)
//! from the Sun's altitude, then ranks the Moon, the planets, the brighter
//! galaxies, clusters and nebulae and the constellations by when they are
//! best seen and what it takes to see them from the user's sky, with the
//! Moon's light taken into account (Krisciunas and Schaefer 1991).
//!
//! Later steps add the terrain horizon, equipment, weather and the log.
//! The crate does no network access itself.

mod curve;
mod night;
mod seeing;
mod tonight;

pub use curve::Curve;
pub use night::{HORIZON_REFRACTION, Night, NightKind, STEP, SUNRISE_ALTITUDE, Timeline, Track, Twilight};
pub use seeing::{EXTINCTION, Instrument, airmass, limit_at, moonlight};
pub use tonight::{Entry, Hidden, Inputs, MoonTonight, NightSky, Passage, Target, Tonight, plan, plan_in};
