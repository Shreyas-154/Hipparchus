// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

// Constellation figures. Each instance is one star-to-star segment, cut
// into short pieces so it follows the great circle, which the
// stereographic projection draws as a curve.

struct SegmentIn {
    @location(0) a_dir: vec3<f32>,
    @location(1) a_vel: vec3<f32>,
    @location(2) b_dir: vec3<f32>,
    @location(3) b_vel: vec3<f32>,
};

struct LineOut {
    @builtin(position) pos: vec4<f32>,
    // Signed distance from the line's centre, pixels.
    @location(0) across: f32,
    @location(1) @interpolate(flat) half_width: f32,
};

const PIECES: u32 = 12u;
const LINE_COLOR: vec3<f32> = vec3<f32>(0.16, 0.30, 0.62);
const LINE_ALPHA: f32 = 0.45;

@vertex
fn vs_figure(@builtin(vertex_index) vi: u32, seg: SegmentIn) -> LineOut {
    var out: LineOut;
    out.pos = CULLED;
    out.across = 0.0;
    out.half_width = 1.0;
    if !has_flag(FLAG_FIGURES) {
        return out;
    }

    let years = frame.stars.x;
    let a = normalize(seg.a_dir + seg.a_vel * years);
    let b = normalize(seg.b_dir + seg.b_vel * years);
    let piece = vi / 6u;
    let t0 = f32(piece) / f32(PIECES);
    let t1 = f32(piece + 1u) / f32(PIECES);
    let n0 = project((frame.icrs_to_view * vec4<f32>(normalize(mix(a, b, t0)), 0.0)).xyz);
    let n1 = project((frame.icrs_to_view * vec4<f32>(normalize(mix(a, b, t1)), 0.0)).xyz);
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
    let half_width = 0.6 * pr;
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
    return out;
}

@fragment
fn fs_figure(in: LineOut) -> @location(0) vec4<f32> {
    let cov = 1.0 - smoothstep(in.half_width - 0.5, in.half_width + 0.5, abs(in.across));
    let a = cov * LINE_ALPHA;
    return vec4<f32>(LINE_COLOR * a, a);
}
