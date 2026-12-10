// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// The sky-view table, redrawn every frame: the light the air scatters
// toward the observer from every direction, lit by the Sun and the Moon,
// in cd/m². The same integration as Scattering::sky in sky_core.

@group(1) @binding(0) var transmittance_table: texture_2d<f32>;
@group(1) @binding(1) var multiple_table: texture_2d<f32>;
@group(1) @binding(2) var clamp_sampler: sampler;

const SKY_STEPS: i32 = 32;
const MULTIPLE_SIZE: vec2<f32> = vec2<f32>(32.0, 32.0);

fn multiple_at(r: f32, mu_s: f32) -> vec3<f32> {
    let uv = vec2<f32>(
        to_texel(mu_s * 0.5 + 0.5, MULTIPLE_SIZE.x),
        to_texel(clamp((r - GROUND_KM) / (TOP_KM - GROUND_KM), 0.0, 1.0), MULTIPLE_SIZE.y),
    );
    return textureSampleLevel(multiple_table, clamp_sampler, uv, 0.0).rgb;
}

@vertex
fn vs_skyview(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_skyview(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let view = sky_direction(pos.xy / SKY_VIEW_SIZE);
    let r = frame.sky.y;
    let mu = view.z;
    var ray_length = distance_to_top(r, mu);
    if hits_ground(r, mu) {
        ray_length = distance_to_ground(r, mu);
    }
    var through = vec3<f32>(1.0);
    var light = vec3<f32>(0.0);
    for (var i = 0; i < SKY_STEPS; i++) {
        // Steps grow with distance: the air is densest near the observer.
        let a = f32(i) / f32(SKY_STEPS);
        let b = f32(i + 1) / f32(SKY_STEPS);
        let t0 = ray_length * a * a;
        let t1 = ray_length * b * b;
        let p = vec3<f32>(0.0, 0.0, r) + view * (0.5 * (t0 + t1));
        let rp = length(p);
        let d = densities(rp - GROUND_KM);
        let sigma_r = RAYLEIGH * d.x;
        let sigma_m = MIE_SCATTERING * d.y;
        let sigma_t = extinction(d);
        let step_t = exp(-sigma_t * (t1 - t0));
        let integral = select((1.0 - step_t) / sigma_t, vec3<f32>(t1 - t0), sigma_t < vec3<f32>(1e-12));
        for (var k = 0; k < 2; k++) {
            let source = select(frame.sun, frame.moon, k == 1);
            if source.w <= 0.0 {
                continue;
            }
            let mu_s = dot(p, source.xyz) / rp;
            let sun = transmittance_to_space(rp, mu_s);
            let ms = multiple_at(rp, mu_s);
            let c = dot(view, source.xyz);
            let scattered = sigma_r * (rayleigh_phase(c) * sun + ms) + sigma_m * (mie_phase(c) * sun + ms);
            light += source.w * SUNLIGHT * through * scattered * integral;
        }
        through *= step_t;
    }
    return vec4<f32>(light, 1.0);
}
