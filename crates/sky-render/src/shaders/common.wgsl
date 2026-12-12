// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Shared by every shader: the per-frame uniforms, the path from catalogue
// to screen, and the projection. `Frame` must match FrameUniforms in
// scene.rs. The astrometry and refraction below mirror sky_core's
// astrometry.rs and refraction.rs, so stars land exactly where the CPU
// places labels and picks.

struct Frame {
    icrs_to_enu: mat4x4<f32>,
    enu_to_view: mat4x4<f32>,
    view_to_enu: mat4x4<f32>,
    // local frame to true equator and equinox of date
    enu_to_eqd: mat4x4<f32>,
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
    // observer's velocity over c (ICRS axes), sqrt(1 - v^2/c^2)
    aberration: vec4<f32>,
    // unit vector from the Sun to the observer, light-bending scale (rad)
    bending: vec4<f32>,
    // observer's position from the Sun, AU (ICRS axes)
    parallax: vec4<f32>,
    // tan z and tan^3 z coefficients (rad), Bennett scale, 1 if on
    refraction: vec4<f32>,
    // true direction of the Sun (local frame), its illuminance above the air (lux)
    sun: vec4<f32>,
    // the same for the Moon (zero illuminance without an ephemeris)
    moon: vec4<f32>,
    // exposure, observer's distance from the Earth's centre (km), ground
    // luminance (cd/m²), 1 if the atmosphere is drawn
    sky: vec4<f32>,
    // light pollution at the zenith (cd/m^2), magnitudes added to the eye's limit
    night: vec4<f32>,
    flags: vec4<u32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;

const FLAG_GROUND: u32 = 1u;
const FLAG_ALTAZ_GRID: u32 = 2u;
const FLAG_EQ_GRID: u32 = 4u;
const FLAG_FIGURES: u32 = 8u;
const FLAG_SELECTION: u32 = 16u;
const FLAG_BOUNDARIES: u32 = 32u;
const FLAG_DEEPSKY: u32 = 64u;
const FLAG_PHOTOS: u32 = 128u;

// A position that every rasteriser discards (z outside [0, 1]).
const CULLED: vec4<f32> = vec4<f32>(0.0, 0.0, 2.0, 1.0);

fn has_flag(bit: u32) -> bool {
    return (frame.flags.x & bit) != 0u;
}

// Catalogue direction to the direction seen from the observer at this
// date: proper motion, then annual parallax (`plx` in radians).
fn astrometric(dir: vec3<f32>, vel: vec3<f32>, plx: f32) -> vec3<f32> {
    return normalize(dir + vel * frame.stars.x - plx * frame.parallax.xyz);
}

// Bending by the Sun's gravity, then aberration.
fn apparent(p: vec3<f32>) -> vec3<f32> {
    let e = frame.bending.xyz;
    let pe = dot(p, e);
    let q = p + (e - p * pe) * (frame.bending.w / max(1.0 + pe, 1e-6));
    let v = frame.aberration.xyz;
    let g = frame.aberration.w;
    return normalize(q * g + v * (1.0 + dot(q, v) / (1.0 + g)));
}

const ARCMIN: f32 = 2.9088821e-4;
// Where Bennett's formula peaks, degrees (sqrt(7.31) - 4.4).
const BENNETT_PEAK: f32 = -1.6962988;

// Refraction in radians at observed altitude `h` (radians).
fn refraction_at(h: f32) -> f32 {
    let r = frame.refraction;
    let deg = degrees(h);
    let held = max(deg, BENNETT_PEAK);
    let fade = smoothstep(BENNETT_PEAK - 20.0, BENNETT_PEAK, deg);
    let low = r.z * ARCMIN / tan(radians(held + 7.31 / (held + 4.4))) * fade;
    let tan_z = 1.0 / tan(radians(max(deg, 5.0)));
    let high = (r.x + r.y * tan_z * tan_z) * tan_z;
    return mix(low, high, smoothstep(5.0, 15.0, deg));
}

// Observed altitude for true altitude `h`, by Newton's method.
fn observed_altitude(h: f32) -> f32 {
    var o = h + refraction_at(h);
    for (var i = 0; i < 3; i++) {
        let f = o - refraction_at(o) - h;
        let slope = (refraction_at(o + 1e-4) - refraction_at(o - 1e-4)) / 2e-4;
        o -= f / (1.0 - slope);
    }
    return o;
}

// True local direction to observed. Vertex shaders only (it branches).
fn refract(enu: vec3<f32>) -> vec3<f32> {
    let horizontal = length(enu.xy);
    if frame.refraction.w == 0.0 || horizontal < 1e-7 {
        return enu;
    }
    let o = observed_altitude(atan2(enu.z, horizontal));
    return vec3<f32>(enu.xy * (cos(o) / horizontal), sin(o));
}

// Observed local direction to true. Branch-free, for fragment shaders that
// take derivatives afterwards.
fn unrefract(enu: vec3<f32>) -> vec3<f32> {
    let horizontal = max(length(enu.xy), 1e-7);
    let o = atan2(enu.z, horizontal);
    let t = o - refraction_at(o) * frame.refraction.w;
    return vec3<f32>(enu.xy * (cos(t) / horizontal), sin(t));
}

// Where an astrometric ICRS direction is seen, in the local frame.
fn observed(p: vec3<f32>) -> vec3<f32> {
    return refract((frame.icrs_to_enu * vec4<f32>(apparent(p), 0.0)).xyz);
}

fn enu_to_view(enu: vec3<f32>) -> vec3<f32> {
    return (frame.enu_to_view * vec4<f32>(enu, 0.0)).xyz;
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
