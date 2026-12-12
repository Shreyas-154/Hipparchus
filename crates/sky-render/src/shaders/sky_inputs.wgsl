// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// What the main pass reads about the sky: the sky-view table drawn this
// frame and the transmittance table, the Milky Way, and how light becomes
// a pixel.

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

// The glow of the Milky Way: NASA's Deep Star Maps 2020 without its bright
// stars, plate carrée in right ascension (0h in the middle, increasing to
// the left) and declination, calibrated by the pipeline.
@group(1) @binding(4) var milky_way_map: texture_2d<f32>;
@group(1) @binding(5) var milky_way_sampler: sampler;

// Its light at a pixel showing `enu`, cd/m², dimmed by the air.
fn milky_way(enu: vec3<f32>) -> vec3<f32> {
    // Where the pixel looks on the celestial sphere (ICRS). Aberration, at
    // 20″, is far below the map's 5′ pixels.
    let icrs = (vec4<f32>(unrefract(enu), 0.0) * frame.icrs_to_enu).xyz;
    let u = fract(0.5 - atan2(icrs.y, icrs.x) / (2.0 * PI));
    let v = 0.5 - asin(clamp(icrs.z, -1.0, 1.0)) / PI;
    // The right ascension's derivatives across the seam, without a jump.
    var du = vec2<f32>(dpdx(u), dpdy(u));
    du -= round(du);
    let c = textureSampleGrad(milky_way_map, milky_way_sampler, vec2<f32>(u, v), vec2<f32>(du.x, dpdx(v)),
        vec2<f32>(du.y, dpdy(v))).rgb;
    // Light this faint is seen with little colour.
    let light = mix(vec3<f32>(luma(c)), c, 0.3) * frame.night.w;
    return light * through_air(enu);
}

// How much of the light of broad, faint things (the Milky Way, nebulae)
// reaches the eye through the air toward `enu`: a quarter magnitude per
// airmass, as for the stars.
fn through_air(enu: vec3<f32>) -> f32 {
    let up = max(enu.z, 0.0);
    let airmass = 1.0 / (up + 0.025 * exp(-11.0 * up));
    return select(1.0, pow(10.0, -0.1 * (airmass - 1.0)), frame.sky.w > 0.0);
}
