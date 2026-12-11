// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Constellation figures and boundaries. Each instance is one segment, a
// figure's from star to star or a boundary's between two points of an
// arc, cut into short pieces so it follows the great circle, which the
// stereographic projection draws as a curve. Boundaries are dashed.

struct SegmentIn {
    @location(0) a_dir: vec3<f32>,
    @location(1) a_vel: vec3<f32>,
    @location(2) b_dir: vec3<f32>,
    @location(3) b_vel: vec3<f32>,
    // Parallax of each end, radians.
    @location(4) plx: vec2<f32>,
    @location(5) kind: u32,
    // Angle along the boundary arc to this segment's start, radians.
    @location(6) start: f32,
};

struct LineOut {
    @builtin(position) pos: vec4<f32>,
    // Signed distance from the line's centre, pixels.
    @location(0) across: f32,
    @location(1) @interpolate(flat) half_width: f32,
    // Distance along the segment, pixels (for dashes).
    @location(2) along: f32,
    @location(3) @interpolate(flat) kind: u32,
};

const PIECES: u32 = 12u;
const KIND_FIGURE: u32 = 0u;
const KIND_BOUNDARY: u32 = 1u;
const FIGURE_COLOR: vec3<f32> = vec3<f32>(0.16, 0.30, 0.62);
const FIGURE_ALPHA: f32 = 0.45;
const BOUNDARY_COLOR: vec3<f32> = vec3<f32>(0.46, 0.38, 0.25);
const BOUNDARY_ALPHA: f32 = 0.40;
// Dash and gap, pixels at a pixel ratio of 1.
const DASH: f32 = 6.0;
const GAP: f32 = 4.0;

@vertex
fn vs_figure(@builtin(vertex_index) vi: u32, seg: SegmentIn) -> LineOut {
    var out: LineOut;
    out.pos = CULLED;
    out.across = 0.0;
    out.half_width = 1.0;
    out.along = 0.0;
    out.kind = seg.kind;
    let flag = select(FLAG_FIGURES, FLAG_BOUNDARIES, seg.kind == KIND_BOUNDARY);
    if !has_flag(flag) {
        return out;
    }

    let a = astrometric(seg.a_dir, seg.a_vel, seg.plx.x);
    let b = astrometric(seg.b_dir, seg.b_vel, seg.plx.y);
    let piece = vi / 6u;
    let t0 = f32(piece) / f32(PIECES);
    let t1 = f32(piece + 1u) / f32(PIECES);
    // Each piece end goes through aberration and refraction like a star,
    // so lines meet their stars and bend with the sky near the horizon.
    let n0 = project(enu_to_view(observed(normalize(mix(a, b, t0)))));
    let n1 = project(enu_to_view(observed(normalize(mix(a, b, t1)))));
    if n0.z == 0.0 || n1.z == 0.0 {
        return out;
    }

    let half_viewport = frame.viewport.xy * 0.5;
    let p0 = n0.xy * half_viewport;
    let p1 = n1.xy * half_viewport;
    let d = p1 - p0;
    let len = length(d);
    // Pieces near the antipode of the view project absurdly long; skip.
    if len < 1e-3 || len > 4.0 * max(frame.viewport.x, frame.viewport.y) {
        return out;
    }
    let normal = vec2<f32>(-d.y, d.x) / len;

    let pr = frame.proj.w;
    let half_width = select(0.6, 0.45, seg.kind == KIND_BOUNDARY) * pr;
    let reach = half_width + 1.0;

    // Two triangles per piece: (along, side) for each of 6 vertices.
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    let c = corners[vi % 6u];
    let px = mix(p0, p1, c.x) + normal * c.y * reach;
    out.pos = vec4<f32>(px / half_viewport, 0.0, 1.0);
    out.across = c.y * reach;
    out.half_width = half_width;
    // Distance along the whole arc, in pixels at this segment's scale, so
    // dashes run on across pieces and segments. Pieces of one segment are
    // near enough the same length on screen.
    // From the chord: acos of a dot product near 1 is too coarse in f32.
    let seg_angle = max(2.0 * asin(clamp(0.5 * length(a - b), 0.0, 1.0)), 1e-9);
    let px_per_radian = len * f32(PIECES) / seg_angle;
    out.along = (seg.start * px_per_radian + (f32(piece) + c.x) * len) / pr;
    return out;
}

@fragment
fn fs_figure(in: LineOut) -> @location(0) vec4<f32> {
    var cov = 1.0 - smoothstep(in.half_width - 0.5, in.half_width + 0.5, abs(in.across));
    var color = FIGURE_COLOR;
    var alpha = FIGURE_ALPHA;
    if in.kind == KIND_BOUNDARY {
        let phase = in.along % (DASH + GAP);
        cov *= 1.0 - smoothstep(DASH - 0.5, DASH + 0.5, phase);
        color = BOUNDARY_COLOR;
        alpha = BOUNDARY_ALPHA;
    }
    let a = cov * alpha;
    return vec4<f32>(color * a, a);
}
