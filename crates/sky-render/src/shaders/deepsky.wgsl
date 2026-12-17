// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Galaxies, clusters and nebulae as chart symbols. Each object is an
// instanced quad; the fragment shader draws its symbol's outline. Every
// symbol is drawn at the object's true size, turned to its position angle
// (north when unknown), with a few pixels' floor so small ones stay
// visible. It fades with the same limit as the stars, so the sky behind
// hides the faint ones and daylight hides them all, and it steps back as
// the object's photo, if it has one, fades in.
//
// The same objects, drawn again by vs_glow and fs_glow, give the soft
// light of each that has no photo (glows.rs): its catalogue brightness
// spread over its ellipse with the falloff of its kind, added to the sky's
// light before the exposure as a photo's is.

struct DeepSkyIn {
    @location(0) dir: vec3<f32>,
    // Visual magnitude, or an estimate of it; 15 when unknown.
    @location(1) mag: f32,
    // Semi-major and semi-minor axes (radians), position angle (radians,
    // north through east).
    @location(2) shape: vec3<f32>,
    // The symbol, with HAS_PHOTO set for an object with a photo.
    @location(3) symbol: u32,
    // The glow's luminance (cd/m²) for a profile of 1, 0 for none, and
    // its colour.
    @location(4) glow: f32,
    @location(5) tint: vec4<f32>,
};

struct DeepSkyOut {
    @builtin(position) pos: vec4<f32>,
    // Offset from the centre in pixels, along the major and minor axes.
    @location(0) local: vec2<f32>,
    // Semi-major and semi-minor axes (pixels), line half-width (pixels),
    // opacity.
    @location(1) @interpolate(flat) size: vec4<f32>,
    @location(2) @interpolate(flat) symbol: u32,
};

// Mirrors sky_catalog::Symbol, in the renderer's order.
const SYMBOL_GALAXY: u32 = 0u;
const SYMBOL_OPEN_CLUSTER: u32 = 1u;
const SYMBOL_GLOBULAR: u32 = 2u;
const SYMBOL_NEBULA: u32 = 3u;
const SYMBOL_PLANETARY: u32 = 4u;
// Mirrors renderer::HAS_PHOTO.
const HAS_PHOTO: u32 = 256u;
// The photo fades in as the object's semi-major axis grows over these
// logical pixels. Mirrors photos::FADE_FROM_PX and FADE_TO_PX.
const PHOTO_FADE_FROM: f32 = 4.0;
const PHOTO_FADE_TO: f32 = 16.0;
// What is left of a symbol over its photo.
const OVER_PHOTO: f32 = 0.25;

// Smallest drawn radius, logical pixels.
const MIN_RADIUS: f32 = 4.5;
const DEEP_TAU: f32 = 6.2831853;

const GALAXY_COLOR: vec3<f32> = vec3<f32>(0.78, 0.42, 0.38);
const CLUSTER_COLOR: vec3<f32> = vec3<f32>(0.80, 0.68, 0.34);
const NEBULA_COLOR: vec3<f32> = vec3<f32>(0.34, 0.70, 0.58);
const PLANETARY_COLOR: vec3<f32> = vec3<f32>(0.42, 0.60, 0.92);
const OTHER_COLOR: vec3<f32> = vec3<f32>(0.58, 0.60, 0.66);

// Where a catalogue direction lands on screen, in NDC (z = 0 if not).
fn deep_ndc(dir: vec3<f32>) -> vec3<f32> {
    return project(enu_to_view(observed(astrometric(dir, vec3<f32>(0.0), 0.0))));
}

@vertex
fn vs_deepsky(@builtin(vertex_index) vi: u32, d: DeepSkyIn) -> DeepSkyOut {
    var out: DeepSkyOut;
    out.pos = CULLED;
    out.local = vec2<f32>(0.0);
    out.size = vec4<f32>(0.0);
    out.symbol = d.symbol & 255u;
    if !has_flag(FLAG_DEEPSKY) {
        return out;
    }
    let enu = observed(astrometric(d.dir, vec3<f32>(0.0), 0.0));
    if has_flag(FLAG_GROUND) && enu.z < 0.0 {
        return out;
    }
    // frame.night.z: how much fainter than the stars a symbol is still
    // drawn, more as the field narrows (scene::deep_sky_headroom).
    let t = visible_limit(frame.stars.y, luma(sky_luminance(enu)), frame.night.y) + frame.night.z - d.mag;
    if t <= 0.0 {
        return out;
    }
    let ndc = project(enu_to_view(enu));
    if ndc.z == 0.0 {
        return out;
    }
    let pr = frame.proj.w;
    let half_viewport = frame.viewport.xy * 0.5;

    // The major axis on the sky: north turned toward east by the position
    // angle. Project its end to find the axis on screen.
    var north = vec3<f32>(0.0, 0.0, 1.0) - d.dir * d.dir.z;
    if length(north) < 1e-4 {
        north = vec3<f32>(1.0, 0.0, 0.0);
    }
    north = normalize(north);
    let east = cross(north, d.dir);
    let axis = north * cos(d.shape.z) + east * sin(d.shape.z);
    let semi = max(d.shape.x, 1e-6);
    let tip = deep_ndc(normalize(d.dir + axis * tan(semi)));
    var along = vec2<f32>(0.0, 1.0);
    var semi_major = 0.0;
    if tip.z != 0.0 {
        let delta = (tip.xy - ndc.xy) * half_viewport;
        semi_major = length(delta);
        if semi_major > 1e-3 {
            along = delta / semi_major;
        }
    }
    let floor_px = MIN_RADIUS * pr;
    let a = max(semi_major, floor_px);
    var ratio = 1.0;
    let symbol = d.symbol & 255u;
    if symbol == SYMBOL_GALAXY {
        // Galaxies keep their shape; one of unknown shape is drawn 2:1.
        ratio = select(0.5, clamp(d.shape.y / d.shape.x, 0.1, 1.0), d.shape.x > 0.0);
    } else if symbol == SYMBOL_NEBULA && d.shape.x > 0.0 {
        // Nebulae are drawn as rectangles of their size.
        ratio = clamp(d.shape.y / d.shape.x, 0.2, 1.0);
    }
    let b = max(a * ratio, floor_px * 0.5);
    // Nothing larger than the screen's diagonal a few times over.
    let cap = 4.0 * length(frame.viewport.xy);
    if a > cap {
        return out;
    }

    let w = 0.65 * pr;
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let local = corner * vec2<f32>(a + 2.0 * w + 1.0, b + 2.0 * w + 1.0);
    let across = vec2<f32>(-along.y, along.x);
    let offset = along * local.x + across * local.y;
    out.pos = vec4<f32>(ndc.xy + offset / half_viewport, 0.0, 1.0);
    out.local = local;
    var shown = 1.0;
    if (d.symbol & HAS_PHOTO) != 0u && has_flag(FLAG_PHOTOS) {
        shown = mix(1.0, OVER_PHOTO, smoothstep(PHOTO_FADE_FROM * pr, PHOTO_FADE_TO * pr, semi_major));
    }
    out.size = vec4<f32>(a, b, w, clamp(t / 0.75, 0.0, 1.0) * 0.9 * shown);
    return out;
}

@fragment
fn fs_deepsky(in: DeepSkyOut) -> @location(0) vec4<f32> {
    let a = in.size.x;
    let b = in.size.y;
    let w = in.size.z;
    let p = in.local;
    var dist = 1e9;
    var color = OTHER_COLOR;
    switch in.symbol {
        case 0u: {
            // Ellipse: |f - 1| / |grad f|, f = length(p / (a, b)).
            let f = length(p / vec2<f32>(a, b));
            let grad = length(p / vec2<f32>(a * a, b * b)) / max(f, 1e-6);
            dist = abs(f - 1.0) / max(grad, 1e-6);
            color = GALAXY_COLOR;
        }
        case 1u: {
            // Dashed circle.
            let r = length(p);
            let dashes = clamp(round(DEEP_TAU * a / (5.0 * w + 4.0)), 8.0, 72.0);
            let phase = fract(atan2(p.y, p.x) / DEEP_TAU * dashes);
            dist = select(1e9, abs(r - a), phase < 0.55);
            color = CLUSTER_COLOR;
        }
        case 2u: {
            // Circle with a cross through it.
            let r = length(p);
            let bar = select(1e9, min(abs(p.x), abs(p.y)), max(abs(p.x), abs(p.y)) <= a);
            dist = min(abs(r - a), bar);
            color = CLUSTER_COLOR;
        }
        case 3u: {
            // Rectangle.
            let q = abs(p) - vec2<f32>(a, b);
            dist = abs(length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0));
            color = NEBULA_COLOR;
        }
        case 4u: {
            // Small circle with four ticks out to the full radius.
            let r = length(p);
            let inner = 0.55 * a;
            let tick = select(1e9, min(abs(p.x), abs(p.y)), r >= inner && r <= a);
            dist = min(abs(r - inner), tick);
            color = PLANETARY_COLOR;
        }
        default: {
            // Diamond.
            dist = abs(abs(p.x) + abs(p.y) - a) * 0.70710678;
        }
    }
    let alpha = (1.0 - smoothstep(w - 0.5, w + 0.5, dist)) * in.size.w;
    if alpha <= 0.0 {
        discard;
    }
    return vec4<f32>(color * alpha, alpha);
}

// The glows. Mirror glows::GALAXY_FALL, GLOBULAR_CORE and REACH.
const GLOW_GALAXY_FALL: f32 = 3.0;
const GLOW_GLOBULAR_CORE: f32 = 0.2;
const GLOW_REACH: f32 = 1.25;

struct GlowOut {
    @builtin(position) pos: vec4<f32>,
    // Where this point lies across the ellipse, in semi-axes.
    @location(0) rho: vec2<f32>,
    // The light (cd/m², RGB) for a profile of 1, faded in.
    @location(1) @interpolate(flat) light: vec3<f32>,
    @location(2) @interpolate(flat) symbol: u32,
};

// The share of its middle's light an object gives `rho` semi-axes out.
// Mirrors glows::profile.
fn glow_profile(symbol: u32, rho: f32) -> f32 {
    switch symbol {
        case 0u: {
            return exp(-GLOW_GALAXY_FALL * rho) * (1.0 - smoothstep(0.85, GLOW_REACH, rho));
        }
        case 2u: {
            let r = rho / GLOW_GLOBULAR_CORE;
            return (1.0 - smoothstep(0.8, 1.1, rho)) / (1.0 + r * r);
        }
        case 3u: {
            return 1.0 - smoothstep(0.55, 1.1, rho);
        }
        case 4u: {
            return 1.0 - smoothstep(0.85, 1.05, rho);
        }
        default: {
            return 0.0;
        }
    }
}

@vertex
fn vs_glow(@builtin(vertex_index) vi: u32, d: DeepSkyIn) -> GlowOut {
    var out: GlowOut;
    out.pos = CULLED;
    out.rho = vec2<f32>(0.0);
    out.light = vec3<f32>(0.0);
    out.symbol = d.symbol & 255u;
    // A photo, when shown, stands in for the glow.
    if !has_flag(FLAG_PHOTOS) || d.glow <= 0.0 || (d.symbol & HAS_PHOTO) != 0u {
        return out;
    }
    let enu = observed(astrometric(d.dir, vec3<f32>(0.0), 0.0));
    if has_flag(FLAG_GROUND) && enu.z < -0.05 {
        return out;
    }
    let ndc = project(enu_to_view(enu));
    if ndc.z == 0.0 {
        return out;
    }
    let pr = frame.proj.w;
    let half_viewport = frame.viewport.xy * 0.5;
    // The major axis on screen, as for the symbol.
    var north = vec3<f32>(0.0, 0.0, 1.0) - d.dir * d.dir.z;
    if length(north) < 1e-4 {
        north = vec3<f32>(1.0, 0.0, 0.0);
    }
    north = normalize(north);
    let east = cross(north, d.dir);
    let axis = north * cos(d.shape.z) + east * sin(d.shape.z);
    let tip = deep_ndc(normalize(d.dir + axis * tan(max(d.shape.x, 1e-6))));
    if tip.z == 0.0 {
        return out;
    }
    let delta = (tip.xy - ndc.xy) * half_viewport;
    let a = length(delta);
    // It fades in as it grows on screen, as a photo does: too small, it is
    // no more than its symbol.
    let fade = smoothstep(PHOTO_FADE_FROM * pr, PHOTO_FADE_TO * pr, a);
    if fade <= 0.0 {
        return out;
    }
    let along = delta / a;
    let across = vec2<f32>(-along.y, along.x);
    let ratio = select(1.0, clamp(d.shape.y / d.shape.x, 0.1, 1.0), d.shape.y > 0.0);
    let corner = (vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0) * GLOW_REACH;
    let local = corner * vec2<f32>(a, a * ratio);
    out.pos = vec4<f32>(ndc.xy + (along * local.x + across * local.y) / half_viewport, 0.0, 1.0);
    out.rho = corner;
    out.light = d.tint.rgb * (d.glow * fade);
    return out;
}

@fragment
fn fs_glow(in: GlowOut) -> @location(0) vec4<f32> {
    // The direction this pixel shows, as the background found it, so the
    // sky under the glow is the sky beside it.
    let enu = (frame.view_to_enu * vec4<f32>(unproject(in.pos.xy), 0.0)).xyz;
    let p = glow_profile(in.symbol, length(in.rho));
    if p <= 0.0 || (has_flag(FLAG_GROUND) && enu.z < 0.0) {
        discard;
    }
    let sky = sky_luminance(enu) + milky_way(enu);
    return vec4<f32>(tone(sky + in.light * (p * through_air(enu))), 1.0);
}
