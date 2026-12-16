// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Hipparchus sky renderer: stars, the Sun, Moon and planets,
//! constellation figures, grids, ground, horizon and labels, drawn with
//! wgpu.
//!
//! It takes a `Scene` each frame and knows nothing about the interface or
//! the app's state. The draw order is background, figures, stars, the
//! discs of the Sun, Moon and planets, overlay (grids, ground, selection),
//! labels.

mod atmosphere;
pub mod camera;
pub mod labels;
mod night;
mod photos;
mod renderer;
pub mod scene;
mod surfaces;

pub use camera::{Camera, Projector};
pub use labels::GlyphInstance;
pub use night::{NightFilter, RED_BRIGHTNESS, red_for};
pub use renderer::{DrawList, Imagery, Renderer, open_device};
pub use scene::{FrameUniforms, Scene, Selection, SkyLight, Toggles, build_uniforms, pick};
