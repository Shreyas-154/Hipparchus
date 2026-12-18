// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Discs of the Sun, Moon and planets. Each is a screen-aligned quad around
// where the body is seen. Every pixel is turned back into a direction and
// unrefracted, then followed to the body: the line of sight meets its
// globe (a sphere, or a spheroid flattened at the poles as Jupiter and
// Saturn are) at a point whose latitude and longitude pick the colour from
// the body's map, and whose slope to the Sun shades it. A disc near the
// horizon is squashed exactly as refraction squashes the real Sun and Moon.
//
// Saturn's rings lie in its equatorial plane. The line of sight crosses
// that plane at a distance from the centre that picks the ring's optical
// depth and colour from the ring profile; the rings are lit from the side
// the Sun is on, shadowed by the globe, and cast their own shadow on it.
//
// A small disc (under CLOSE_RADIUS) is followed from its pixel's offset
// from the centre instead, through a map from pixels to directions that
// the CPU works out in double precision with the projection and refraction
// (renderer.rs, on_screen): directions as single-precision unit vectors are
// good to about 0.01″, and Pluto's disc is 0.1″ across.
//
// Light is physical: the disc's luminance (dimmed and reddened by the air
// on the CPU) plus the sky in front of it, through the eye's exposure. So
// the Moon is dazzling at night and pale by day. The glow around the Sun
// and Moon is the sky's own, scattered by the air in the sky-view table.

struct BodyIn {
    // Apparent direction in the local frame, before refraction; the
    // equatorial angular radius, radians.
    @location(0) center: vec4<f32>,
    // Unit vector from the body toward the Sun (zero for the Sun); kind:
    // 0 the Sun, 1 a rocky surface, 2 a cloudy one.
    @location(1) toward_sun: vec4<f32>,
    // Luminance of the lit surface seen through the air, cd/m²; opacity,
    // which fades the whole disc in as it grows.
    @location(2) luminance: vec4<f32>,
    // The map's axes in the local frame: prime meridian, 90° east, north
    // pole; with the polar radius over the equatorial, 1 for rings, and
    // the map's scale (0 without a map).
    @location(3) axis_x: vec4<f32>,
    @location(4) axis_y: vec4<f32>,
    @location(5) axis_z: vec4<f32>,
    // Moons whose shadows may fall on it: where each is in the map's
    // axes, in equatorial radii, and its radius (0 for none).
    @location(6) caster_0: vec4<f32>,
    @location(7) caster_1: vec4<f32>,
    @location(8) caster_2: vec4<f32>,
    @location(9) caster_3: vec4<f32>,
    // The Sun's angular radius seen from the body, radians.
    @location(10) sun: vec4<f32>,
    // Where the centre is drawn, in pixels of the target; 1 if it can be,
    // else 0; pixels per radian there.
    @location(11) pixel: vec4<f32>,
    // The true direction's change for a pixel right, and a pixel down.
    @location(12) per_px_right: vec4<f32>,
    @location(13) per_px_down: vec4<f32>,
};

struct BodyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) center: vec3<f32>,
    @location(1) @interpolate(flat) toward_sun: vec3<f32>,
    // radius (rad), kind, pixels per radian, opacity
    @location(2) @interpolate(flat) params: vec4<f32>,
    @location(3) @interpolate(flat) luminance: vec3<f32>,
    @location(4) @interpolate(flat) axis_x: vec4<f32>,
    @location(5) @interpolate(flat) axis_y: vec4<f32>,
    @location(6) @interpolate(flat) axis_z: vec4<f32>,
    @location(7) @interpolate(flat) caster_0: vec4<f32>,
    @location(8) @interpolate(flat) caster_1: vec4<f32>,
    @location(9) @interpolate(flat) caster_2: vec4<f32>,
    @location(10) @interpolate(flat) caster_3: vec4<f32>,
    @location(11) @interpolate(flat) sun_radius: f32,
    // The centre in pixels, and the change of direction per pixel right
    // (xyz) and down (xyz), packed.
    @location(12) @interpolate(flat) close_a: vec4<f32>,
    @location(13) @interpolate(flat) close_b: vec4<f32>,
};

@group(2) @binding(0) var surface_map: texture_2d<f32>;
@group(2) @binding(1) var ring_profile: texture_2d<f32>;
@group(2) @binding(2) var surface_sampler: sampler;

// Quad half-size in radii: the disc, plus room for its edge and for the
// squash of refraction; for Saturn, its rings.
const DISC_REACH: f32 = 1.4;
const RING_REACH: f32 = 2.45;
// Discs smaller than this (radians, about 20″) are drawn from pixel
// offsets; larger ones from each pixel's direction, which follows
// refraction's squash exactly across a low Sun or Moon.
const CLOSE_RADIUS: f32 = 1e-4;
// Light on the night side: earthshine on the Moon, nothing much elsewhere.
const NIGHT_SIDE: f32 = 0.0004;
// The span of the ring profile, in Saturn's equatorial radii (mirrors
// RINGS_INNER_KM and RINGS_OUTER_KM in sky-ephem over 60,268 km).
const RING_INNER: f32 = 1.227849;
const RING_OUTER: f32 = 2.331254;
// What the lit globe of a cloudy planet reflects, for ringlight to match.
const GLOBE_REFLECTANCE: f32 = 0.5;
const TAU: f32 = 6.28318531;

@vertex
fn vs_body(@builtin(vertex_index) vi: u32, b: BodyIn) -> BodyOut {
    var out: BodyOut;
    out.pos = CULLED;
    out.center = b.center.xyz;
    out.toward_sun = b.toward_sun.xyz;
    out.luminance = b.luminance.xyz;
    out.params = vec4<f32>(b.center.w, b.toward_sun.w, 1.0, b.luminance.w);
    out.axis_x = b.axis_x;
    out.axis_y = b.axis_y;
    out.axis_z = b.axis_z;
    out.caster_0 = b.caster_0;
    out.caster_1 = b.caster_1;
    out.caster_2 = b.caster_2;
    out.caster_3 = b.caster_3;
    out.sun_radius = b.sun.x;
    out.close_a = vec4<f32>(b.pixel.xy, b.per_px_right.xy);
    out.close_b = vec4<f32>(b.per_px_right.z, b.per_px_down.xyz);

    // Placed where the CPU found it, exactly, with the stereographic
    // scale there in pixels per radian.
    if b.pixel.z == 0.0 {
        return out;
    }
    let ndc = vec2<f32>(b.pixel.x * 2.0 * frame.viewport.z - 1.0, 1.0 - b.pixel.y * 2.0 * frame.viewport.w);
    let px_per_rad = b.pixel.w;
    let reach = select(DISC_REACH, RING_REACH, b.axis_y.w > 0.0);
    let half_px = max(b.center.w * px_per_rad * reach, 2.0 * frame.proj.w);
    let margin = half_px * 2.0 * frame.viewport.zw;
    if any(abs(ndc.xy) > vec2<f32>(1.0) + margin) {
        return out;
    }
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    out.pos = vec4<f32>(ndc.xy + corner * margin, 0.0, 1.0);
    out.params.z = px_per_rad;
    return out;
}

// A vector in the body's axes.
fn body_axes(v: vec3<f32>, ax: vec3<f32>, ay: vec3<f32>, az: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(v, ax), dot(v, ay), dot(v, az));
}

// Where the line p + t·dir (body axes, equatorial radii) first meets the
// globe for t > 0; a soft 0 to 1 by how deep it passes, for shadows.
fn globe_blocks(p: vec3<f32>, dir: vec3<f32>, polar: f32) -> f32 {
    let s = vec3<f32>(1.0, 1.0, 1.0 / polar);
    let o = p * s;
    let d = dir * s;
    let a = dot(d, d);
    let b = dot(o, d);
    let c = dot(o, o) - 1.0;
    let disc = b * b - a * c;
    // In front of the line's start, and the line passes inside the globe.
    return select(0.0, smoothstep(0.0, 0.002, disc / a), b < 0.0 && c > 0.0);
}

// How much sunlight a moon at `m` (xyz, its radius in w; body axes,
// equatorial radii) leaves at the globe's point `p`: its umbra, the soft
// penumbra around it, or, when it is too far for an umbra, the
// ring-shaped antumbra. `sun` is the Sun's direction, `spread` its
// angular radius.
fn moon_shadow(m: vec4<f32>, p: vec3<f32>, sun: vec3<f32>, spread: f32) -> f32 {
    let q = m.xyz - p;
    let t = dot(q, sun);
    if m.w <= 0.0 || t <= 0.0 {
        return 1.0;
    }
    let d = length(q - sun * t);
    let half = t * spread;
    // The fraction of the Sun hidden at the shadow's centre.
    let depth = min(1.0, (m.w * m.w) / max(half * half, 1e-12));
    return 1.0 - depth * (1.0 - smoothstep(abs(m.w - half), m.w + half, d));
}

// The ring profile at `r` equatorial radii: particle albedo times colour,
// and the normal optical depth.
fn ring_at(r: f32) -> vec4<f32> {
    let u = (r - RING_INNER) / (RING_OUTER - RING_INNER);
    let t = textureSampleLevel(ring_profile, surface_sampler, vec2<f32>(clamp(u, 0.0, 1.0), 0.5), 0.0);
    let inside = u > 0.0 && u < 1.0;
    let depth = select(0.0, -log(max(t.a, 1.0 / 255.0)), inside);
    return vec4<f32>(select(vec3<f32>(0.0), t.rgb, inside), depth);
}

@fragment
fn fs_body(in: BodyOut) -> @location(0) vec4<f32> {
    // The direction this pixel shows, and its true direction.
    let seen = (frame.view_to_enu * vec4<f32>(unproject(in.pos.xy), 0.0)).xyz;
    let d = unrefract(seen);
    let c = in.center;
    let r = in.params.x;
    let ax = in.axis_x.xyz;
    let ay = in.axis_y.xyz;
    let az = in.axis_z.xyz;
    let polar = in.axis_x.w;

    // The pixel's offset across the disc, in equatorial radii,
    // perpendicular to the line of sight; the line itself runs o + s·c,
    // s growing away from the observer. For a small disc, from the pixel's
    // offset from the centre.
    let from_centre = in.pos.xy - in.close_a.xy;
    let per_right = vec3<f32>(in.close_a.zw, in.close_b.x);
    let close = (per_right * from_centre.x + in.close_b.yzw * from_centre.y) / sin(r);
    let o = select((d - c * dot(d, c)) / sin(r), close, r < CLOSE_RADIUS);
    // In the body's axes, scaled so the globe is the unit sphere.
    let scale = vec3<f32>(1.0, 1.0, 1.0 / polar);
    let ob = body_axes(o, ax, ay, az) * scale;
    let cb = body_axes(c, ax, ay, az) * scale;
    let qa = dot(cb, cb);
    let qb = dot(ob, cb);
    let qc = dot(ob, ob) - 1.0;
    let disc = qb * qb - qa * qc;
    // 1 on the limb, less inside; the edge is smoothed over a pixel.
    let rho = sqrt(max(1.0 - disc / qa, 0.0));
    let edge_px = (rho - 1.0) * r * in.params.z;
    let globe_cover = (1.0 - smoothstep(-0.5, 0.5, edge_px)) * in.params.w;
    // The point of the globe seen here (the nearest point off the disc).
    let s_globe = (-qb - sqrt(max(disc, 0.0))) / qa;
    let p_scaled = ob + s_globe * cb;
    let p_body = p_scaled / scale;
    let n_body = normalize(p_scaled * scale);
    let normal = ax * n_body.x + ay * n_body.y + az * n_body.z;
    let mu = max(dot(normal, -c), 0.0);

    // Its colour from the map: planetocentric latitude and east longitude.
    // The longitude's derivatives are taken across the seam at ±180°
    // without a jump, so the map does not blur there.
    let u = atan2(p_body.y, p_body.x) / TAU + 0.5;
    let v = 0.5 - atan2(p_body.z, length(p_body.xy)) / PI;
    var du = vec2<f32>(dpdx(u), dpdy(u));
    du -= round(du);
    let texel = textureSampleGrad(surface_map, surface_sampler, vec2<f32>(u, v), vec2<f32>(du.x, dpdx(v)),
        vec2<f32>(du.y, dpdy(v))).rgb;
    let map_scale = in.axis_z.w;
    let albedo = select(vec3<f32>(1.0), texel * map_scale, map_scale > 0.0);

    // The rings: where the line of sight crosses Saturn's equator plane,
    // and where the globe's point would see the Sun through that plane.
    let has_rings = in.axis_y.w > 0.0;
    let sun_b = body_axes(in.toward_sun, ax, ay, az);
    let ob_true = body_axes(o, ax, ay, az);
    let cb_true = body_axes(c, ax, ay, az);
    let s_ring = -ob_true.z / select(cb_true.z, 1e-6, abs(cb_true.z) < 1e-6);
    let ring_point = ob_true + s_ring * cb_true;
    let ring = ring_at(length(ring_point.xy));
    let t_shadow = -p_body.z / select(sun_b.z, 1e-6, abs(sun_b.z) < 1e-6);
    let shadow_point = p_body + t_shadow * sun_b;
    let ring_over_globe = ring_at(length(shadow_point.xy));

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
        // The rings' shadow on the globe, where the Sun shines through them.
        if has_rings && t_shadow > 0.0 {
            shade *= exp(-ring_over_globe.a / max(abs(sun_b.z), 1e-3));
        }
        // The shadows of its moons.
        let spread = in.sun_radius;
        shade *= moon_shadow(in.caster_0, p_body, sun_b, spread) * moon_shadow(in.caster_1, p_body, sun_b, spread)
            * moon_shadow(in.caster_2, p_body, sun_b, spread) * moon_shadow(in.caster_3, p_body, sun_b, spread);
        shade = max(shade, NIGHT_SIDE);
    }
    let globe = in.luminance * shade * albedo;

    // The rings' own light: lit from the side the Sun is on (single
    // scattering in a layer of particles), dim from the other side, and
    // dark in the globe's shadow.
    var ring_light = vec3<f32>(0.0);
    var ring_cover = 0.0;
    if has_rings && ring.a > 0.0 {
        let mu_v = max(abs(cb_true.z), 1e-3);
        let mu_s = max(abs(sun_b.z), 1e-3);
        let tau = ring.a;
        let lit_side = sign(sun_b.z) == sign(-cb_true.z);
        var reflect = 0.0;
        if lit_side {
            reflect = mu_s / (mu_s + mu_v) * (1.0 - exp(-tau * (1.0 / mu_s + 1.0 / mu_v)));
        } else {
            reflect = select(mu_s / (mu_v - mu_s) * (exp(-tau / mu_v) - exp(-tau / mu_s)), tau / mu_v * exp(-tau / mu_v),
                abs(mu_v - mu_s) < 1e-3);
        }
        let shadowed = globe_blocks(ring_point, sun_b, polar);
        ring_cover = (1.0 - exp(-tau / mu_v)) * in.params.w;
        ring_light = in.luminance * ring.rgb * max(reflect, 0.0) / GLOBE_REFLECTANCE * (1.0 - shadowed)
            / max(1.0 - exp(-tau / mu_v), 1e-4);
    }

    // The globe and rings, nearer over farther, premultiplied.
    let ring_front = s_ring < s_globe || globe_cover <= 0.0;
    var own = vec3<f32>(0.0);
    var cover = 0.0;
    if ring_front {
        own = ring_light * ring_cover + globe * globe_cover * (1.0 - ring_cover);
        cover = ring_cover + globe_cover * (1.0 - ring_cover);
    } else {
        own = globe * globe_cover + ring_light * ring_cover * (1.0 - globe_cover);
        cover = globe_cover + ring_cover * (1.0 - globe_cover);
    }
    if cover <= 0.0 {
        discard;
    }
    // The air between us and the body adds its own light in front. Where
    // that sky light dominates (the night side of the Moon by day) the
    // pixel is toned exactly as the sky around it; where the body's own
    // light dominates, its hue is kept (an orange setting Sun).
    let body = own / cover;
    let sky = sky_luminance(seen);
    let l = body + sky;
    let w = luma(body) / max(luma(l), 1e-12);
    return vec4<f32>(mix(tone(l), tone_keep_hue(l), w) * cover, cover);
}
