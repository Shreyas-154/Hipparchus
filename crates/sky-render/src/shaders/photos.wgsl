// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

// Photographs of galaxies, clusters and nebulae, each drawn where it lies
// on the sky. A photo is a grid of GRID × GRID cells; each corner is put on
// the sky by the photo's gnomonic projection and then through the same
// path as the stars (aberration, the local frame, refraction), so the
// photo's stars sit under the catalogue's. Its light is added to the sky's
// own before the exposure: tone(sky + photo), written with Max blending so
// overlapping photos never add up.

struct PhotoIn {
    // The tangent point (ICRS), and the luminance (cd/m²) drawn for a
    // linear value of 1, already faded.
    @location(0) centre: vec4<f32>,
    // East at the tangent point, and how many of the photo's pixels its
    // edges fade over.
    @location(1) east: vec4<f32>,
    // North at the tangent point, and the power each pixel's linear
    // luminance is taken to, undoing the stretch the photo was published
    // with.
    @location(2) north: vec4<f32>,
    // Radians on the tangent plane (east, north) per pixel (right, down):
    // m00, m01, m10, m11.
    @location(3) matrix: vec4<f32>,
    // The tangent point's pixel, and the photo's width and height.
    @location(4) pixel: vec4<f32>,
};

struct PhotoOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Width and height (pixels), feather (pixels), luminance scale.
    @location(1) @interpolate(flat) size: vec4<f32>,
    @location(2) @interpolate(flat) stretch: f32,
};

// Cells along each side. Mirrors photos::GRID.
const GRID: u32 = 24u;

@group(2) @binding(0) var photo_map: texture_2d<f32>;
@group(2) @binding(1) var photo_sampler: sampler;

@vertex
fn vs_photo(@builtin(vertex_index) vi: u32, p: PhotoIn) -> PhotoOut {
    var out: PhotoOut;
    out.size = vec4<f32>(p.pixel.zw, p.east.w, p.centre.w);
    out.stretch = p.north.w;
    // Two triangles per cell: corners (0,0) (1,0) (0,1), (0,1) (1,0) (1,1).
    let cell = vi / 6u;
    let k = vi % 6u;
    let corner = vec2<f32>(f32(k == 1u || k == 4u || k == 5u), f32(k == 2u || k == 3u || k == 5u));
    let uv = (vec2<f32>(f32(cell % GRID), f32(cell / GRID)) + corner) / f32(GRID);
    out.uv = uv;
    let d = uv * p.pixel.zw - p.pixel.xy;
    let xi = p.matrix.x * d.x + p.matrix.y * d.y;
    let eta = p.matrix.z * d.x + p.matrix.w * d.y;
    let dir = normalize(p.centre.xyz + p.east.xyz * xi + p.north.xyz * eta);
    let ndc = project(enu_to_view(observed(astrometric(dir, vec3<f32>(0.0), 0.0))));
    out.pos = select(CULLED, vec4<f32>(ndc.xy, 0.0, 1.0), ndc.z != 0.0);
    return out;
}

@fragment
fn fs_photo(in: PhotoOut) -> @location(0) vec4<f32> {
    // The direction this pixel shows, exactly as the background found it,
    // so the sky under the photo is the sky beside it.
    let enu = (frame.view_to_enu * vec4<f32>(unproject(in.pos.xy), 0.0)).xyz;
    // The photo's edges fade out, and nothing is drawn below the ground.
    let px = in.uv * in.size.xy;
    let edge = min(min(px.x, in.size.x - px.x), min(px.y, in.size.y - px.y));
    let feather = smoothstep(0.0, in.size.z, edge);
    // Sampled before any pixel is discarded: both take derivatives.
    let c = textureSample(photo_map, photo_sampler, in.uv).rgb;
    let sky = sky_luminance(enu) + milky_way(enu);
    if feather <= 0.0 || (has_flag(FLAG_GROUND) && enu.z < 0.0) {
        discard;
    }
    // The pixel's luminance unstretched, keeping its colour.
    let y = luma(c);
    let unstretched = c * (pow(y, in.stretch) / max(y, 1e-6));
    let light = unstretched * (in.size.w * feather * through_air(enu));
    return vec4<f32>(tone(sky + light), 1.0);
}
