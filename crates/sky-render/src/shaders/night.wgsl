// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Red night mode (DESIGN.md section 6): the finished frame, sky and
// interface, mapped to red by its luminance. Y is taken in linear light;
// the red shown is Y^(1/2.2) scaled by the red brightness M, written so
// the sRGB target shows exactly that value.

@group(0) @binding(0) var frame: texture_2d<f32>;
// x: the red brightness M.
@group(0) @binding(1) var<uniform> night: vec4<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the screen.
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        return v / 12.92;
    }
    return pow((v + 0.055) / 1.055, 2.4);
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    // An sRGB texture gives linear light when loaded.
    let colour = textureLoad(frame, vec2<i32>(at.xy), 0).rgb;
    let y = dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722));
    let shown = pow(clamp(y, 0.0, 1.0), 1.0 / 2.2) * night.x;
    return vec4<f32>(srgb_to_linear(shown), 0.0, 0.0, 1.0);
}
