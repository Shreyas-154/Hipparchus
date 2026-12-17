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
mod glows;
pub mod labels;
mod night;
mod photos;
mod renderer;
mod rescale;
pub mod scene;
mod surfaces;

pub use camera::{Camera, Projector};
pub use labels::GlyphInstance;
pub use night::{NightFilter, RED_BRIGHTNESS, red_for};
pub use renderer::{DrawList, GpuChoice, Imagery, Renderer, list_adapters, open_device};
pub use rescale::{RENDER_SCALES, Rescale, scaled_size};
pub use scene::{FrameUniforms, Scene, Selection, SkyLight, Toggles, build_uniforms, pick};

#[cfg(test)]
mod shader_tests {
    use wgpu::naga;

    const COMMON: &str = include_str!("shaders/common.wgsl");
    const AIR: &str = include_str!("shaders/air.wgsl");
    const SKY_INPUTS: &str = include_str!("shaders/sky_inputs.wgsl");

    fn check(label: &str, source: &str) {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{label} does not parse:\n{}", e.emit_to_string(source)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::default())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{label} is not valid:\n{}", e.emit_to_string(source)));
    }

    /// Every shader compiles, put together as the renderer does, so a
    /// mistake fails here and not when the app starts on someone's GPU.
    #[test]
    fn every_shader_compiles() {
        for (label, body) in [
            ("sky.wgsl", include_str!("shaders/sky.wgsl")),
            ("stars.wgsl", include_str!("shaders/stars.wgsl")),
            ("bodies.wgsl", include_str!("shaders/bodies.wgsl")),
            ("deepsky.wgsl", include_str!("shaders/deepsky.wgsl")),
            ("photos.wgsl", include_str!("shaders/photos.wgsl")),
        ] {
            check(label, &[COMMON, AIR, SKY_INPUTS, body].join("\n"));
        }
        // The sky-view table brings its own inputs.
        check("skyview.wgsl", &[COMMON, AIR, include_str!("shaders/skyview.wgsl")].join("\n"));
        check("figures.wgsl", &[COMMON, include_str!("shaders/figures.wgsl")].join("\n"));
        check("labels.wgsl", &[COMMON, include_str!("shaders/labels.wgsl")].join("\n"));
        check("night.wgsl", include_str!("shaders/night.wgsl"));
        check("rescale.wgsl", include_str!("shaders/rescale.wgsl"));
    }

    #[test]
    fn a_broken_shader_is_caught() {
        let broken = include_str!("shaders/rescale.wgsl").replace("var stretch: sampler", "var smooth: sampler");
        assert!(std::panic::catch_unwind(|| check("broken", &broken)).is_err());
    }
}
