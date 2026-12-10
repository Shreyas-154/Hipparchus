// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Discs of the Sun, Moon and planets. Each is a screen-aligned quad around
// where the body is seen. Every pixel is turned back into a direction and
// unrefracted, then compared with the body's true direction, so a disc
// near the horizon is squashed exactly as refraction squashes the real
// Sun and Moon. The lit side follows the direction of the Sun.
//
// Light is physical: the disc's luminance (dimmed and reddened by the air
// on the CPU) plus the sky in front of it, through the eye's exposure. So
// the Moon is dazzling at night and pale by day. The glow around the Sun
// and Moon is the sky's own, scattered by the air in the sky-view table.

struct BodyIn {
    // Apparent direction in the local frame, before refraction.
    @location(0) center: vec3<f32>,
    // Angular radius, radians.
    @location(1) radius: f32,
    // Unit vector from the body toward the Sun (zero for the Sun).
    @location(2) toward_sun: vec3<f32>,
    // 0 the Sun, 1 a rocky surface, 2 a cloudy one.
    @location(3) kind: f32,
    // Luminance of the lit surface seen through the air, cd/m².
    @location(4) luminance: vec3<f32>,
    // Fades the whole disc in as it grows.
    @location(5) opacity: f32,
};

struct BodyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) center: vec3<f32>,
    @location(1) @interpolate(flat) toward_sun: vec3<f32>,
    // radius (rad), kind, pixels per radian, opacity
    @location(2) @interpolate(flat) params: vec4<f32>,
    @location(3) @interpolate(flat) luminance: vec3<f32>,
};

// Quad half-size in radii: the disc, plus room for its edge and for the
// squash of refraction.
const DISC_REACH: f32 = 1.4;
// Light on the night side: earthshine on the Moon, nothing much elsewhere.
const NIGHT_SIDE: f32 = 0.0004;

@vertex
fn vs_body(@builtin(vertex_index) vi: u32, b: BodyIn) -> BodyOut {
    var out: BodyOut;
    out.pos = CULLED;
    out.center = b.center;
    out.toward_sun = b.toward_sun;
    out.luminance = b.luminance;
    out.params = vec4<f32>(b.radius, b.kind, 1.0, b.opacity);

    let v = enu_to_view(refract(b.center));
    let ndc = project(v);
    if ndc.z == 0.0 {
        return out;
    }
    // Stereographic scale at this point, pixels per radian.
    let px_per_rad = frame.proj.x * frame.viewport.y / (1.0 - v.z);
    let half_px = max(b.radius * px_per_rad * DISC_REACH, 2.0 * frame.proj.w);
    let margin = half_px * 2.0 * frame.viewport.zw;
    if any(abs(ndc.xy) > vec2<f32>(1.0) + margin) {
        return out;
    }
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    out.pos = vec4<f32>(ndc.xy + corner * margin, 0.0, 1.0);
    out.params.z = px_per_rad;
    return out;
}

@fragment
fn fs_body(in: BodyOut) -> @location(0) vec4<f32> {
    // The direction this pixel shows, and its true direction.
    let seen = (frame.view_to_enu * vec4<f32>(unproject(in.pos.xy), 0.0)).xyz;
    let d = unrefract(seen);
    let c = in.center;
    let r = in.params.x;
    // Angle from the centre; the cross product keeps it exact for the
    // tiny angles of planets (a dot product would lose them in f32).
    let angle = atan2(length(cross(d, c)), dot(d, c));
    let edge_px = (angle - r) * in.params.z;
    let coverage = (1.0 - smoothstep(-0.5, 0.5, edge_px)) * in.params.w;

    // The point of the sphere seen here, in units of the radius: offset o
    // across the disc, and mu the cosine of the angle to the line of sight.
    let o = (d - c * dot(d, c)) / sin(r);
    let mu = sqrt(max(1.0 - dot(o, o), 0.0));
    let normal = o - c * mu;

    var shade = 1.0;
    if in.params.y == 0.0 {
        // The Sun: darker toward the limb.
        shade = 0.4 + 0.6 * mu;
    } else {
        let mu0 = dot(normal, in.toward_sun);
        if in.params.y == 1.0 {
            // Rocky (Lommel-Seeliger): evenly bright when full, as the Moon is.
            shade = select(0.0, 2.0 * mu0 / max(mu0 + mu, 1e-4), mu0 > 0.0);
        } else {
            // Cloudy (Lambert): darker toward the limb and the terminator.
            shade = max(mu0, 0.0);
        }
        shade = max(shade, NIGHT_SIDE);
    }
    // The air between us and the body adds its own light in front. Where
    // that sky light dominates (the night side of the Moon by day) the
    // pixel is toned exactly as the sky around it; where the body's own
    // light dominates, its hue is kept (an orange setting Sun).
    let own = in.luminance * shade;
    let sky = sky_luminance(seen);
    let l = own + sky;
    let w = luma(own) / max(luma(l), 1e-12);
    return vec4<f32>(mix(tone(l), tone_keep_hue(l), w) * coverage, coverage);
}
