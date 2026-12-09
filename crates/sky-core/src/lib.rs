// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Astronomy maths for Hipparchus: time scales and calendars, Earth
//! orientation, coordinate frames, star colours. No files, no graphics and
//! no other crates, so all of it can be tested on its own.

pub mod color;
pub mod earth;
pub mod frames;
pub mod math;
pub mod time;

pub use frames::{Observer, SkyFrame};
pub use math::{Mat3, Vec3};
