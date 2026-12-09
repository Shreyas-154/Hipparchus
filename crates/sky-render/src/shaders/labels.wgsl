// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

// Text labels. Placement happens on the CPU (labels.rs), which also drops
// labels that would overlap; this only draws pixel-aligned glyph quads.

struct GlyphIn {
    // Top-left, pixels, y down.
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
};

struct GlyphOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var atlas_sampler: sampler;

@vertex
fn vs_glyph(@builtin(vertex_index) vi: u32, g: GlyphIn) -> GlyphOut {
    var out: GlyphOut;
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let px = g.pos + corner * g.size;
    out.pos = vec4<f32>(px.x * frame.viewport.z * 2.0 - 1.0, 1.0 - px.y * frame.viewport.w * 2.0, 0.0, 1.0);
    out.uv = mix(g.uv.xy, g.uv.zw, corner);
    // Colours are given as sRGB bytes; the target expects linear light.
    out.color = vec4<f32>(pow(g.color.rgb, vec3<f32>(2.2)), g.color.a);
    return out;
}

@fragment
fn fs_glyph(in: GlyphOut) -> @location(0) vec4<f32> {
    let coverage = textureSampleLevel(atlas, atlas_sampler, in.uv, 0.0).r;
    let a = in.color.a * coverage;
    return vec4<f32>(in.color.rgb * a, a);
}
