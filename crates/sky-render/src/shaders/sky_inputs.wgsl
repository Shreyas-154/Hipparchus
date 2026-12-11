// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// What the main pass reads about the sky: the sky-view table drawn this
// frame and the transmittance table, and how light becomes a pixel.

@group(1) @binding(0) var sky_view: texture_2d<f32>;
@group(1) @binding(1) var transmittance_table: texture_2d<f32>;
// Wraps in azimuth, clamps in elevation.
@group(1) @binding(2) var sky_sampler: sampler;
@group(1) @binding(3) var clamp_sampler: sampler;

// Everything seen in direction `enu` behind the stars, cd/m²: light
// scattered by the air, the natural night sky and light pollution.
fn sky_luminance(enu: vec3<f32>) -> vec3<f32> {
    let elevation = asin(clamp(enu.z, -1.0, 1.0));
    let night = night_glow(elevation) * (NIGHT_SKY_ZENITH * NIGHT_TINT + frame.night.x * POLLUTION_TINT);
    if frame.sky.w == 0.0 {
        return night;
    }
    let scattered = textureSampleLevel(sky_view, sky_sampler, sky_uv(enu), 0.0).rgb;
    return min(scattered, vec3<f32>(6.0e4)) + night;
}

// Luminance to display value, with the exposure the eye has adapted to.
fn tone(l: vec3<f32>) -> vec3<f32> {
    return 1.0 - exp(-frame.sky.x * l);
}

// The same, keeping the hue of very bright light: an orange setting Sun
// stays orange instead of clipping to white.
fn tone_keep_hue(l: vec3<f32>) -> vec3<f32> {
    let peak = max(max(l.r, l.g), max(l.b, 1e-12));
    return l / peak * (1.0 - exp(-frame.sky.x * peak));
}
