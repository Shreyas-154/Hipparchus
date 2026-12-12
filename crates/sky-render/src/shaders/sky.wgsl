// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Full-screen passes: the sky background (drawn first) and the overlay of
// grids, ground, horizon and selection ring (drawn last). Each pixel is
// turned back into a direction, so lines are exact at any field of view.

@vertex
fn vs_fullscreen(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_background(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // The sky as the eye sees it: day, twilight, moonlight or the dark
    // night sky, with the glow of the Milky Way, through the exposure the
    // eye has adapted to. The sky's own light hides the Milky Way's as it
    // does outdoors.
    let enu = (frame.view_to_enu * vec4<f32>(unproject(pos.xy), 0.0)).xyz;
    return vec4<f32>(tone(sky_luminance(enu) + milky_way(enu)), 1.0);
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
    // Through the air, as the stars are: a quarter magnitude per airmass.
    let up = max(enu.z, 0.0);
    let airmass = 1.0 / (up + 0.025 * exp(-11.0 * up));
    let through = select(1.0, pow(10.0, -0.1 * (airmass - 1.0)), frame.sky.w > 0.0);
    return light * through;
}

// Coverage of grid lines every `step` degrees, `width` pixels wide, for a
// coordinate `c` in degrees that changes by `w` degrees per pixel.
fn grid_coverage(c: f32, w: f32, step: f32, width: f32) -> f32 {
    let deg = abs(fract(c / step + 0.5) - 0.5) * step;
    let px = deg / max(w, 1e-6);
    return 1.0 - smoothstep(width * 0.5 - 0.5, width * 0.5 + 0.5, px);
}

// Coverage of a single line at `c` = 0.
fn line_coverage(c: f32, w: f32, width: f32) -> f32 {
    let px = abs(c) / max(w, 1e-6);
    return 1.0 - smoothstep(width * 0.5 - 0.5, width * 0.5 + 0.5, px);
}

// Screen-space rate of change of an angle in degrees that wraps at ±180°,
// without the spike where it wraps: the same angle remapped to [0, 360)
// wraps at 0° instead, so one of the two is smooth at every pixel.
fn angle_width(a: f32) -> f32 {
    let shifted = fract(a / 360.0) * 360.0;
    return min(fwidth(a), fwidth(shifted));
}

// Meridians crowd together near a pole; fade them where they would be
// closer than a few pixels apart.
fn meridian_fade(step: f32, w: f32) -> f32 {
    return smoothstep(6.0, 16.0, step / max(w, 1e-6));
}

@fragment
fn fs_overlay(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let v = unproject(pos.xy);
    // The pixel shows the observed sky; the equatorial grid is drawn where
    // apparent places of date are seen, so it is unrefracted first.
    let enu = (frame.view_to_enu * vec4<f32>(v, 0.0)).xyz;
    let eqd = (frame.enu_to_eqd * vec4<f32>(unrefract(enu), 0.0)).xyz;
    let alt = degrees(asin(clamp(enu.z, -1.0, 1.0)));
    let az = degrees(atan2(enu.x, enu.y));
    let dec = degrees(asin(clamp(eqd.z, -1.0, 1.0)));
    let ra = degrees(atan2(eqd.y, eqd.x));

    // Derivatives must be taken in uniform control flow, so all up front.
    let w_alt = fwidth(alt);
    let w_az = angle_width(az);
    let w_dec = fwidth(dec);
    let w_ra = angle_width(ra);
    let pr = frame.proj.w;

    var out = vec4<f32>(0.0);

    if has_flag(FLAG_EQ_GRID) {
        let parallels = grid_coverage(dec, w_dec, frame.grid.y, pr);
        let meridians = grid_coverage(ra, w_ra, frame.grid.z, pr) * meridian_fade(frame.grid.z, w_ra);
        let equator = line_coverage(dec, w_dec, 2.0 * pr);
        out = over(out, vec3<f32>(0.16, 0.32, 0.6), max(max(parallels, meridians) * 0.45, equator * 0.8));
    }

    if has_flag(FLAG_ALTAZ_GRID) {
        let almucantars = grid_coverage(alt, w_alt, frame.grid.x, pr);
        let verticals = grid_coverage(az, w_az, frame.grid.x, pr) * meridian_fade(frame.grid.x, w_az);
        out = over(out, vec3<f32>(0.55, 0.38, 0.18), max(almucantars, verticals) * 0.45);
    }

    if has_flag(FLAG_GROUND) {
        // Ground below the horizon, lit by the sky and the Sun or Moon, a
        // little lighter toward the horizon; with an anti-aliased edge.
        let below = 1.0 - smoothstep(-0.5, 0.5, alt / max(w_alt, 1e-6));
        let lit = vec3<f32>(0.85, 1.0, 0.78) * tone(vec3<f32>(frame.sky.z));
        let ground = mix(lit * 0.55, lit, clamp(1.0 + alt / 20.0, 0.0, 1.0));
        out = over(out, ground, below);
        out = over(out, vec3<f32>(0.32, 0.38, 0.48), line_coverage(alt, w_alt, 1.5 * pr) * 0.8);

        // Cardinal ticks standing on the horizon; north in red.
        let height_px = alt / max(w_alt, 1e-6);
        let tick_height = select(0.0, 1.0, height_px > 0.0 && height_px < 16.0 * pr);
        for (var i = 0; i < 4; i++) {
            let target_az = f32(i) * 90.0;
            let d = fract((az - target_az) / 360.0 + 0.5) * 360.0 - 180.0;
            let cov = line_coverage(d, w_az, 2.0 * pr) * tick_height;
            let color = select(vec3<f32>(0.55, 0.6, 0.7), vec3<f32>(0.9, 0.3, 0.25), i == 0);
            out = over(out, color, cov);
        }
    }

    if has_flag(FLAG_SELECTION) {
        let centre = vec2<f32>(frame.selection.x * 0.5 + 0.5, 0.5 - frame.selection.y * 0.5) * frame.viewport.xy;
        let d = length(pos.xy - centre) - frame.selection.z;
        out = over(out, vec3<f32>(0.95, 0.78, 0.35), line_coverage(d, 1.0, 1.5 * pr));
    }

    return out;
}
