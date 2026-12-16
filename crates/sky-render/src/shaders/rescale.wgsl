// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// The render scale: the sky drawn at a lower resolution, stretched to the
// window with bilinear filtering. sRGB textures filter in linear light.

@group(0) @binding(0) var drawn: texture_2d<f32>;
@group(0) @binding(1) var stretch: sampler;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Out {
    // One triangle covering the screen, uv 0 to 1 over it.
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    var out: Out;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(0.5 * (x + 1.0), 0.5 * (1.0 - y));
    return out;
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(drawn, stretch, in.uv).rgb, 1.0);
}
