// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Hipparchus sky renderer: stars, constellation figures, grids,
//! ground, horizon and labels, drawn with wgpu.
//!
//! It takes a `Scene` each frame and knows nothing about the interface or
//! the app's state. The draw order is background, figures, stars, overlay
//! (grids, ground, selection), labels.

pub mod camera;
pub mod labels;
mod renderer;
pub mod scene;

pub use camera::{Camera, Projector};
pub use labels::GlyphInstance;
pub use renderer::{Renderer, open_device};
pub use scene::{FrameUniforms, Scene, Toggles, build_uniforms, pick_star};
