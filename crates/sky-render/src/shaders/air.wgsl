// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// The atmosphere, as in sky_core::scattering: constants, densities, ray
// geometry and the transmittance table's coordinates. Shaders that include
// this declare `transmittance_table` and `clamp_sampler`.
//
// Squares of radii near 6360 km lose kilometres in f32, so differences of
// squares are written as products, (r - R)(r + R), which keep them exact.

const GROUND_KM: f32 = 6360.0;
const TOP_KM: f32 = 6460.0;
const RAYLEIGH: vec3<f32> = vec3<f32>(5.802e-3, 13.558e-3, 33.1e-3);
const RAYLEIGH_HEIGHT: f32 = 8.0;
const MIE_SCATTERING: f32 = 3.996e-3;
const MIE_EXTINCTION: f32 = 4.440e-3;
const MIE_HEIGHT: f32 = 1.2;
const MIE_G: f32 = 0.8;
const OZONE: vec3<f32> = vec3<f32>(0.650e-3, 1.881e-3, 0.085e-3);
const OZONE_CENTRE: f32 = 25.0;
const OZONE_HALF_WIDTH: f32 = 15.0;
const SUNLIGHT: vec3<f32> = vec3<f32>(1.018, 0.998, 0.967);
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
const TRANSMITTANCE_SIZE: vec2<f32> = vec2<f32>(256.0, 64.0);
const SKY_VIEW_SIZE: vec2<f32> = vec2<f32>(256.0, 128.0);
const NIGHT_SKY_ZENITH: f32 = 1.7e-4;
// The natural night sky's colour, at unit luminance: a little blue, as
// the dark sky looks to adapted eyes.
const NIGHT_TINT: vec3<f32> = vec3<f32>(0.78, 1.01, 1.57);
// Light pollution's colour, at unit luminance: the warm glow of street
// lighting reflected by the air.
const POLLUTION_TINT: vec3<f32> = vec3<f32>(1.21, 0.97, 0.70);
// naked_eye_limit(NIGHT_SKY_ZENITH), so a dark sky changes nothing.
const DARK_SKY_LIMIT: f32 = 6.6264;
const PI: f32 = 3.14159265;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, LUMA);
}

fn densities(h: f32) -> vec3<f32> {
    let k = max(h, 0.0);
    return vec3<f32>(
        exp(-k / RAYLEIGH_HEIGHT),
        exp(-k / MIE_HEIGHT),
        max(1.0 - abs(k - OZONE_CENTRE) / OZONE_HALF_WIDTH, 0.0),
    );
}

fn extinction(d: vec3<f32>) -> vec3<f32> {
    return RAYLEIGH * d.x + vec3<f32>(MIE_EXTINCTION * d.y) + OZONE * d.z;
}

fn rayleigh_phase(c: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + c * c);
}

fn mie_phase(c: f32) -> f32 {
    let g2 = MIE_G * MIE_G;
    return 3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + c * c)
        / ((2.0 + g2) * pow(max(1.0 + g2 - 2.0 * MIE_G * c, 1e-6), 1.5));
}

// r² (mu² - 1) + top², without cancellation.
fn top_discriminant(r: f32, mu: f32) -> f32 {
    return (TOP_KM - r) * (TOP_KM + r) + r * r * mu * mu;
}

fn ground_discriminant(r: f32, mu: f32) -> f32 {
    return r * r * mu * mu - (r - GROUND_KM) * (r + GROUND_KM);
}

fn distance_to_top(r: f32, mu: f32) -> f32 {
    return -r * mu + sqrt(max(top_discriminant(r, mu), 0.0));
}

fn distance_to_ground(r: f32, mu: f32) -> f32 {
    return -r * mu - sqrt(max(ground_discriminant(r, mu), 0.0));
}

fn hits_ground(r: f32, mu: f32) -> bool {
    return mu < 0.0 && ground_discriminant(r, mu) >= 0.0;
}

fn to_texel(x: f32, size: f32) -> f32 {
    return 0.5 / size + x * (1.0 - 1.0 / size);
}

fn transmittance_uv(r: f32, mu: f32) -> vec2<f32> {
    let big_h = sqrt((TOP_KM - GROUND_KM) * (TOP_KM + GROUND_KM));
    let rho = sqrt(max((r - GROUND_KM) * (r + GROUND_KM), 0.0));
    let d = distance_to_top(r, mu);
    let d_min = TOP_KM - r;
    let d_max = rho + big_h;
    return vec2<f32>(
        to_texel((d - d_min) / (d_max - d_min), TRANSMITTANCE_SIZE.x),
        to_texel(rho / big_h, TRANSMITTANCE_SIZE.y),
    );
}

// Fraction of light reaching space from radius r in direction cosine mu;
// zero where the ground is in the way.
fn transmittance_to_space(r: f32, mu: f32) -> vec3<f32> {
    if hits_ground(r, mu) {
        return vec3<f32>(0.0);
    }
    return textureSampleLevel(transmittance_table, clamp_sampler, transmittance_uv(r, mu), 0.0).rgb;
}

fn night_sky(elevation: f32) -> f32 {
    return NIGHT_SKY_ZENITH * night_glow(elevation);
}

// How much brighter the night sky is at this elevation than overhead.
fn night_glow(elevation: f32) -> f32 {
    let s = 1.0 - sin(clamp(elevation, 0.0, PI / 2.0));
    return 1.0 + 2.0 * s * s * s;
}

// Naked-eye limiting magnitude against a background in cd/m² (Schaefer).
fn naked_eye_limit(luminance: f32) -> f32 {
    let b = 12.58 - 2.5 * log2(max(luminance, 1e-9)) * 0.30103;
    return 7.93 - 5.0 * log2(pow(10.0, 4.316 - b / 5.0) + 1.0) * 0.30103;
}

// Faintest magnitude drawn: the field's limit, or the eye's limit against
// the sky (in cd/m²) if brighter, for eyes `eye` magnitudes keener than
// the standard observer's, deepened by zoom. Mirrors
// sky_render::atmosphere::visible_limit.
fn visible_limit(field_limit: f32, sky: f32, eye: f32) -> f32 {
    return min(field_limit, naked_eye_limit(sky) + eye + max(field_limit - DARK_SKY_LIMIT, 0.0));
}

// The sky-view table: azimuth across, elevation down the texture, with
// more rows near the horizon where the sky changes fastest.
fn sky_uv(enu: vec3<f32>) -> vec2<f32> {
    let az = atan2(enu.x, enu.y);
    let el = asin(clamp(enu.z, -1.0, 1.0));
    return vec2<f32>(fract(az / (2.0 * PI)), 0.5 + 0.5 * sign(el) * sqrt(abs(el) / (PI / 2.0)));
}

fn sky_direction(uv: vec2<f32>) -> vec3<f32> {
    let az = uv.x * 2.0 * PI;
    let s = 2.0 * (uv.y - 0.5);
    let el = sign(s) * s * s * (PI / 2.0);
    return vec3<f32>(cos(el) * sin(az), cos(el) * cos(az), sin(el));
}
