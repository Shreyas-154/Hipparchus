// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

// Shared by every shader: the per-frame uniforms and the projection.
// Must match FrameUniforms in view.rs.

struct Frame {
    icrs_to_view: mat4x4<f32>,
    icrs_to_enu: mat4x4<f32>,
    view_to_enu: mat4x4<f32>,
    view_to_eqd: mat4x4<f32>,
    // width, height, 1/width, 1/height in pixels
    viewport: vec4<f32>,
    // stereographic scale, aspect (w/h), fov (rad), pixel ratio
    proj: vec4<f32>,
    // years since catalogue epoch, magnitude limit, brightness, saturation
    stars: vec4<f32>,
    // alt-az step, declination step, RA step (degrees)
    grid: vec4<f32>,
    // selected star NDC x, y, ring radius (px)
    selection: vec4<f32>,
    flags: vec4<u32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;

const FLAG_GROUND: u32 = 1u;
const FLAG_ALTAZ_GRID: u32 = 2u;
const FLAG_EQ_GRID: u32 = 4u;
const FLAG_FIGURES: u32 = 8u;
const FLAG_SELECTION: u32 = 16u;

// A position that every rasteriser discards (z outside [0, 1]).
const CULLED: vec4<f32> = vec4<f32>(0.0, 0.0, 2.0, 1.0);

fn has_flag(bit: u32) -> bool {
    return (frame.flags.x & bit) != 0u;
}

// View-space unit vector to NDC (xy), with z = 1 if visible and 0 if the
// point is too close to straight behind the viewer to project.
fn project(v: vec3<f32>) -> vec3<f32> {
    let denom = 1.0 - v.z;
    if denom < 0.02 {
        return vec3<f32>(0.0);
    }
    let s = 2.0 * v.xy / denom;
    return vec3<f32>(s.x * frame.proj.x / frame.proj.y, s.y * frame.proj.x, 1.0);
}

// Framebuffer pixel (y down) to the view-space unit vector seen there.
fn unproject(px: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(px.x * frame.viewport.z * 2.0 - 1.0, 1.0 - px.y * frame.viewport.w * 2.0);
    let s = vec2<f32>(ndc.x * frame.proj.y, ndc.y) / frame.proj.x;
    let r2 = dot(s, s);
    return vec3<f32>(4.0 * s, r2 - 4.0) / (r2 + 4.0);
}

// "Over" compositing of a premultiplied layer `rgb` with coverage `a`.
fn over(dst: vec4<f32>, rgb: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4<f32>(rgb * a + dst.rgb * (1.0 - a), a + dst.a * (1.0 - a));
}
