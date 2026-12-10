// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Stars as instanced, camera-facing quads with a Gaussian profile.
//
// Each star gets an amount of light ("energy", in pixel units) that grows
// with its flux above the magnitude limit, compressed by a power below 1
// so the brightest stars do not swamp the view. Faint stars are fixed-size
// points of lower peak; once the peak would saturate, the profile widens
// instead, so brighter stars look bigger, as they do to the eye.

struct StarIn {
    @location(0) dir: vec3<f32>,
    @location(1) vmag: f32,
    @location(2) vel: vec3<f32>,
    // Parallax, radians.
    @location(3) plx: f32,
    @location(4) color: vec4<f32>,
};

struct StarOut {
    @builtin(position) pos: vec4<f32>,
    // Offset from the star's centre in units of the Gaussian sigma.
    @location(0) local: vec2<f32>,
    // Peak colour (premultiplied by peak intensity).
    @location(1) color: vec3<f32>,
    // Halo strength (bright stars only) and quad half-size in sigmas.
    @location(2) @interpolate(flat) halo: vec2<f32>,
};

// Extinction in magnitudes per airmass (clear, dark site).
const EXTINCTION: f32 = 0.25;
const TAU: f32 = 6.2831853;
// Light of a star at the magnitude limit, and how flux maps to light.
const ENERGY_AT_LIMIT: f32 = 0.5;
const FLUX_EXPONENT: f32 = 0.85;
// Light pollution hides the faint stars, but the bright ones do not look
// that much fainter to the eye: this fraction of the limit it costs is
// given back to the brightness of the stars still seen. A perceptual
// choice, not a measurement.
const POLLUTION_KEPT: f32 = 0.5;
// Sigma of an unsaturated (faint) star and the largest sigma, in pixels.
const SIGMA_MIN: f32 = 0.7;
const SIGMA_MAX: f32 = 6.0;

@vertex
fn vs_star(@builtin(vertex_index) vi: u32, star: StarIn) -> StarOut {
    var out: StarOut;
    out.pos = CULLED;
    out.local = vec2<f32>(0.0);
    out.color = vec3<f32>(0.0);
    out.halo = vec2<f32>(0.0, 1.0);

    // Where the star is seen: parallax, light bending, aberration and
    // refraction all applied.
    let enu = observed(astrometric(star.dir, star.vel, star.plx));
    var vmag = star.vmag;

    if has_flag(FLAG_GROUND) {
        let up = enu.z;
        if up < 0.0 {
            return out;
        }
        // Rozenberg's airmass stays finite at the horizon (about 40).
        let airmass = 1.0 / (up + 0.025 * exp(-11.0 * up));
        vmag += EXTINCTION * (airmass - 1.0);
    }

    // Magnitudes above the limit: the field's limit, or the eye's limit
    // against the sky behind the star if that is brighter (deepened by
    // zooming in, as a telescope does). So at dusk stars near the bright
    // horizon go first, and only the brightest show in daylight.
    let sky = luma(sky_luminance(enu));
    let limit = visible_limit(frame.stars.y, sky, frame.night.y);
    let t = limit - vmag;
    if t <= 0.0 {
        return out;
    }
    let pollution = frame.night.x * night_glow(asin(clamp(enu.z, -1.0, 1.0)));
    let unpolluted = visible_limit(frame.stars.y, max(sky - pollution, 1e-9), frame.night.y);
    let shown = t + POLLUTION_KEPT * max(unpolluted - limit, 0.0);

    let ndc = project(enu_to_view(enu));
    if ndc.z == 0.0 {
        return out;
    }

    let pr = frame.proj.w;
    let flux = pow(10.0, 0.4 * shown);
    let energy = ENERGY_AT_LIMIT * pow(flux, FLUX_EXPONENT) * frame.stars.z * pr * pr;
    var sigma = SIGMA_MIN * pr;
    var peak = energy / (TAU * sigma * sigma);
    if peak > 1.0 {
        sigma = min(sqrt(energy / TAU), SIGMA_MAX * pr);
        peak = 1.0;
    }
    // Fade the last half magnitude so stars do not pop in at the limit.
    peak *= clamp(t / 0.5, 0.0, 1.0);

    let halo = smoothstep(5.0, 8.5, shown);
    let half_size = 3.0 + 5.0 * halo; // in sigmas
    let extent_px = sigma * half_size;

    let margin = extent_px * 2.0 * frame.viewport.zw;
    if any(abs(ndc.xy) > vec2<f32>(1.0) + margin) {
        return out;
    }

    // Triangle strip corners: (-1,-1) (1,-1) (-1,1) (1,1).
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    out.pos = vec4<f32>(ndc.xy + corner * extent_px * 2.0 * frame.viewport.zw, 0.0, 1.0);
    out.local = corner * half_size;
    // Colour vision fails for faint light, so faint stars are drawn whiter.
    let saturation = frame.stars.w * smoothstep(0.15, 1.0, peak);
    let tint = mix(vec3<f32>(1.0), star.color.rgb, saturation);
    out.color = tint * peak;
    out.halo = vec2<f32>(halo, half_size);
    return out;
}

@fragment
fn fs_star(in: StarOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.local, in.local);
    let core = exp(-0.5 * r2);
    // A soft halo for the brightest stars, tapering to zero at the quad edge.
    let r = sqrt(r2);
    let taper = max(0.0, 1.0 - r / in.halo.y);
    let glow = in.halo.x * 0.10 * taper * taper / (1.0 + 0.25 * r2);
    return vec4<f32>(in.color * (core + glow), 0.0);
}
