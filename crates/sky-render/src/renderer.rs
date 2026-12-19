// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! GPU resources and the draw sequence: background, constellation
//! figures, stars, the Sun, Moon and planets, then the overlay of grids and
//! ground, and labels. Used both for the window and for off-screen
//! screenshots.

use crate::atmosphere::{SkyGpu, SkyLighting};
use crate::camera::Projector;
use crate::labels::{GlyphInstance, LabelSet};
use crate::photos::{PhotoInstance, Photos};
use crate::scene::{FrameUniforms, Scene, SkyLight, build_uniforms};
use crate::surfaces::Surfaces;
use bytemuck::{Pod, Zeroable};
use sky_catalog::{SkyData, SurfaceMaps, Symbol};
use sky_core::color::bv_to_rgb;
use sky_core::refraction::Refraction;
use sky_core::scattering::SUNLIGHT;
use sky_core::{Body, Vec3};
use sky_ephem::physical::tint;
use wgpu::util::DeviceExt;

const COMMON_WGSL: &str = include_str!("shaders/common.wgsl");
const AIR_WGSL: &str = include_str!("shaders/air.wgsl");
const SKY_INPUTS_WGSL: &str = include_str!("shaders/sky_inputs.wgsl");

/// A shader module: the shared uniforms and projection, then `parts`.
fn shader(device: &wgpu::Device, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    let source = std::iter::once(COMMON_WGSL).chain(parts.iter().copied()).collect::<Vec<_>>().join("\n");
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// Per-star instance data. Mirrors `StarIn` in stars.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StarInstance {
    dir: [f32; 3],
    vmag: f32,
    vel: [f32; 3],
    /// Parallax, radians.
    plx: f32,
    /// Linear RGB as RGBA8, read as Unorm8x4.
    color: u32,
}

/// One galaxy, cluster or nebula. Mirrors `DeepSkyIn` in deepsky.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DeepSkyInstance {
    dir: [f32; 3],
    /// Visual magnitude, or an estimate of it.
    mag: f32,
    /// Semi-major and semi-minor axes (radians), position angle (radians).
    shape: [f32; 3],
    symbol: u32,
    /// Its glow's luminance, cd/m², for a profile of 1 in its colour; 0
    /// for none (glows.rs).
    glow: f32,
    /// The glow's colour, linear RGB as RGBA8, read as Unorm8x4.
    tint: u32,
}

/// Set in `DeepSkyInstance::symbol` for an object with a photo. Mirrors
/// HAS_PHOTO in deepsky.wgsl.
const HAS_PHOTO: u32 = 256;

impl DeepSkyInstance {
    fn new(d: &sky_catalog::DeepSky, has_photo: bool) -> Self {
        let symbol = match d.kind.symbol() {
            Symbol::Galaxy => 0,
            Symbol::OpenCluster => 1,
            Symbol::GlobularCluster => 2,
            Symbol::Nebula => 3,
            Symbol::PlanetaryNebula => 4,
            Symbol::Other => 5,
        };
        let semi = |arcmin: f32| (f64::from(arcmin).to_radians() / 120.0) as f32;
        let (colour, glow) = crate::glows::glow(d).unwrap_or(([0.0; 3], 0.0));
        let [r, g, b] = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self {
            dir: d.dir,
            mag: d.visual(),
            shape: [semi(d.major), semi(d.minor), d.pa.unwrap_or(0.0).to_radians()],
            symbol: symbol | if has_photo { HAS_PHOTO } else { 0 },
            glow: glow as f32,
            tint: u32::from_le_bytes([r, g, b, 255]),
        }
    }
}

/// One disc of the Sun, Moon or a planet. Mirrors `BodyIn` in bodies.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BodyInstance {
    center: [f32; 3],
    radius: f32,
    toward_sun: [f32; 3],
    kind: f32,
    /// Luminance of the lit surface seen through the air, cd/m².
    luminance: [f32; 3],
    /// Fades the whole disc in as it grows, so a small one never darkens
    /// the bright point drawn beneath it.
    opacity: f32,
    /// The axes of the body's map in the local frame (its prime meridian,
    /// 90° east and its north pole), with its polar radius over its
    /// equatorial one, whether it has rings (1) and its map's scale
    /// (1 / mean luminance, 0 without a map).
    axis_x: [f32; 3],
    polar: f32,
    axis_y: [f32; 3],
    rings: f32,
    axis_z: [f32; 3],
    map_scale: f32,
    /// Up to four moons whose shadows may fall on it: where each is in the
    /// map's axes, in equatorial radii, and its radius (0 for none).
    casters: [[f32; 4]; CASTERS],
    /// The Sun's angular radius seen from it, radians, then spare.
    sun: [f32; 4],
    /// Where its centre is drawn, in pixels of the target (x right, y
    /// down); 1 if it can be drawn, 0 if it is behind the viewer; and
    /// pixels per radian there.
    pixel: [f32; 4],
    /// How the true direction (local frame, radians) moves for a pixel to
    /// the right of its centre, and for a pixel down. See `on_screen`.
    per_px_right: [f32; 4],
    per_px_down: [f32; 4],
}

/// Where a disc whose centre is the true direction `c` (local frame) is
/// drawn: its centre in pixels, whether it can be, the pixels per radian
/// there, and how the true direction moves per pixel right and per pixel
/// down, through the projection and refraction both. All in double
/// precision: a single-precision unit vector is good to about 0.01″, too
/// coarse for a disc as small as Pluto's (0.1″) seen up close, so the
/// shader draws small discs from these and its pixel's offset alone.
fn on_screen(proj: &Projector, refraction: &Refraction, c: Vec3) -> ([f32; 4], [f32; 4], [f32; 4]) {
    const NOWHERE: ([f32; 4], [f32; 4], [f32; 4]) = ([0.0; 4], [0.0; 4], [0.0; 4]);
    // A step small enough that the map from directions to pixels is
    // straight over it, even at the horizon.
    const STEP: f64 = 1e-6;
    let seen = |t: Vec3| proj.enu_to_pixels(refraction.refract(t.normalize()));
    let Some(centre) = seen(c) else { return NOWHERE };
    let e1 = if c.z.abs() < 0.9 { Vec3::new(0.0, 0.0, 1.0) } else { Vec3::new(1.0, 0.0, 0.0) }.cross(c).normalize();
    let e2 = c.cross(e1);
    let slope = |e: Vec3| match (seen(c + e * STEP), seen(c - e * STEP)) {
        (Some(a), Some(b)) => Some(((a.0 - b.0) / (2.0 * STEP), (a.1 - b.1) / (2.0 * STEP))),
        _ => None,
    };
    // Pixels moved for a step along e1, and along e2: the columns of the
    // map's matrix, which is inverted to go from pixels back to the sky.
    let (Some(j1), Some(j2)) = (slope(e1), slope(e2)) else { return NOWHERE };
    let det = j1.0 * j2.1 - j2.0 * j1.1;
    if det.abs() < 1e-12 {
        return NOWHERE;
    }
    let right = (e1 * j2.1 - e2 * j1.1) * (1.0 / det);
    let down = (e2 * j1.0 - e1 * j2.0) * (1.0 / det);
    let per_rad = proj.angle_to_pixels(refraction.refract(c), 1.0);
    let gpu = |v: Vec3| [v.x as f32, v.y as f32, v.z as f32, 0.0];
    ([centre.0 as f32, centre.1 as f32, 1.0, per_rad as f32], gpu(right), gpu(down))
}

/// Room for every body and major moon in the sky.
const MAX_BODIES: usize = 32;

/// Everything one frame draws, worked out on the CPU first.
pub struct DrawList {
    pub uniforms: FrameUniforms,
    /// How many stars to draw: those brighter than the view's limit, the
    /// first in the brightest-first star buffer; 0 with the stars off.
    stars: u32,
    /// Draw the deep-sky objects at all.
    deep_sky: bool,
    /// The photos in view: which, and where and how brightly.
    photos: Vec<(usize, PhotoInstance)>,
    glyphs: Vec<GlyphInstance>,
    /// Farthest first, so a nearer body covers a farther one.
    discs: Vec<BodyInstance>,
    disc_bodies: Vec<Option<Body>>,
    /// Points drawn before the discs, then those drawn after them (moons in
    /// front of their planet), in one list.
    points: Vec<StarInstance>,
    points_behind: usize,
    /// When the sky is drawn smaller than the window: the frame at the
    /// window's full size, for drawing the labels sharp over the stretched
    /// sky with `render_labels`.
    label_frame: Option<FrameUniforms>,
}

/// One line segment: part of a constellation figure (from star to star)
/// or of a boundary. Mirrors `SegmentIn` in figures.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SegmentInstance {
    a_dir: [f32; 3],
    a_vel: [f32; 3],
    b_dir: [f32; 3],
    b_vel: [f32; 3],
    /// Parallax of each end, radians.
    plx: [f32; 2],
    /// SEGMENT_FIGURE or SEGMENT_BOUNDARY.
    kind: u32,
    /// Angle along the whole boundary arc to this segment's start,
    /// radians, so dashes run on from one segment to the next.
    start: f32,
}

const SEGMENT_FIGURE: u32 = 0; // KIND_FIGURE in figures.wgsl
const SEGMENT_BOUNDARY: u32 = 1; // KIND_BOUNDARY
/// Boundary arcs are drawn as great circles between points this close
/// (radians, 2″) to the true arc.
const BOUNDARY_TOLERANCE: f64 = 1e-5;

const FIGURE_PIECES: u32 = 12; // PIECES in figures.wgsl

/// Label pipeline and glyph buffer; absent when no font was found.
struct Labels {
    set: LabelSet,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    /// Rewritten every frame with the glyphs placed for that frame.
    glyphs: wgpu::Buffer,
    capacity: usize,
}

/// The pictures the renderer draws with, each optional: the surfaces of the
/// Moon and planets, the glow of the Milky Way, and photos of deep-sky
/// objects.
#[derive(Clone, Copy, Default)]
pub struct Imagery<'a> {
    pub maps: Option<&'a SurfaceMaps>,
    pub milky_way: Option<&'a sky_catalog::SurfaceMap>,
    pub photos: &'a [sky_catalog::Photo],
}

pub struct Renderer {
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// The frame at the window's full size, for labels over a smaller sky.
    label_uniforms: wgpu::Buffer,
    label_group: wgpu::BindGroup,
    lighting: SkyLighting,
    sky: SkyGpu,
    background: wgpu::RenderPipeline,
    overlay: wgpu::RenderPipeline,
    stars_pipeline: wgpu::RenderPipeline,
    deepsky_pipeline: wgpu::RenderPipeline,
    glows_pipeline: wgpu::RenderPipeline,
    deepsky: wgpu::Buffer,
    deepsky_count: u32,
    photos_pipeline: wgpu::RenderPipeline,
    photos: Photos,
    figures_pipeline: wgpu::RenderPipeline,
    bodies_pipeline: wgpu::RenderPipeline,
    /// The maps of the Moon and planets, and Saturn's rings.
    surfaces: Surfaces,
    stars: wgpu::Buffer,
    /// Rewritten each frame: planets too small for a disc, drawn as stars,
    /// and the discs of the rest.
    body_points: wgpu::Buffer,
    body_discs: wgpu::Buffer,
    /// Each star's V magnitude, in the order of the star buffer.
    star_mags: Vec<f32>,
    segments: wgpu::Buffer,
    segment_count: u32,
    labels: Option<Labels>,
    /// Why labels are off, if they are.
    pub labels_problem: Option<String>,
}

impl Renderer {
    /// `pixel_ratio` sets the size labels are rasterised at, and
    /// `label_font` (a TrueType or OpenType file) their typeface.
    /// `imagery` holds the pictures it draws with.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        data: &SkyData,
        imagery: Imagery,
        pixel_ratio: f64,
        label_font: &[u8],
    ) -> Self {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(size_of::<FrameUniforms>() as u64),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        // The same at the window's full size, for labels drawn over a sky
        // drawn smaller.
        let label_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("label frame uniforms"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let label_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("label frame"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: label_uniforms.as_entire_binding() }],
        });
        let lighting = SkyLighting::new();
        let sky_gpu = SkyGpu::new(device, queue, &layout, &lighting.scattering, imagery.milky_way, |label, body| {
            shader(device, label, &[AIR_WGSL, body])
        });
        // Group 0: the frame; group 1: the sky (labels use group 1 for their
        // glyph atlas instead, with their own layout).
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hipparchus"),
            bind_group_layouts: &[Some(&layout), Some(&sky_gpu.layout)],
            immediate_size: 0,
        });

        let with_sky = |label: &str, body: &str| shader(device, label, &[AIR_WGSL, SKY_INPUTS_WGSL, body]);
        let sky = with_sky("sky.wgsl", include_str!("shaders/sky.wgsl"));
        let stars_sh = with_sky("stars.wgsl", include_str!("shaders/stars.wgsl"));
        let bodies_sh = with_sky("bodies.wgsl", include_str!("shaders/bodies.wgsl"));
        let deepsky_sh = with_sky("deepsky.wgsl", include_str!("shaders/deepsky.wgsl"));
        let photos_sh = with_sky("photos.wgsl", include_str!("shaders/photos.wgsl"));
        let figures_sh = shader(device, "figures.wgsl", &[include_str!("shaders/figures.wgsl")]);

        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        // Photos keep the brighter of themselves and what is already drawn,
        // so where two overlap neither adds to the other.
        let brighter = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let brighter = wgpu::BlendState { color: brighter, alpha: brighter };
        let empty = SurfaceMaps::new();
        let surfaces = Surfaces::new(device, queue, imagery.maps.unwrap_or(&empty));
        // The discs add group 2: each body's map and the ring profile.
        let bodies_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bodies"),
            bind_group_layouts: &[Some(&layout), Some(&sky_gpu.layout), Some(&surfaces.layout)],
            immediate_size: 0,
        });
        let make_with = |pipeline_layout: &wgpu::PipelineLayout,
                         label: &str,
                         module: &wgpu::ShaderModule,
                         vs: &str,
                         fs: &str,
                         buffers: &[Option<wgpu::VertexBufferLayout>],
                         topology: wgpu::PrimitiveTopology,
                         blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let make = |label: &str,
                    module: &wgpu::ShaderModule,
                    vs: &str,
                    fs: &str,
                    buffers: &[Option<wgpu::VertexBufferLayout>],
                    topology: wgpu::PrimitiveTopology,
                    blend: Option<wgpu::BlendState>| {
            make_with(&pipeline_layout, label, module, vs, fs, buffers, topology, blend)
        };

        let star_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Unorm8x4
        ];
        let segment_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Float32x2, 5 => Uint32,
            6 => Float32
        ];
        let body_attrs = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4,
            6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4,
            11 => Float32x4, 12 => Float32x4, 13 => Float32x4
        ];
        let deepsky_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Uint32, 4 => Float32, 5 => Unorm8x4
        ];
        let photo_attrs = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4
        ];
        let tri_list = wgpu::PrimitiveTopology::TriangleList;

        let background = make("background", &sky, "vs_fullscreen", "fs_background", &[], tri_list, None);
        let overlay = make(
            "overlay",
            &sky,
            "vs_fullscreen",
            "fs_overlay",
            &[],
            tri_list,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let stars_pipeline = make(
            "stars",
            &stars_sh,
            "vs_star",
            "fs_star",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<StarInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &star_attrs,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(additive),
        );
        let figures_pipeline = make(
            "figures",
            &figures_sh,
            "vs_figure",
            "fs_figure",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<SegmentInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &segment_attrs,
            })],
            tri_list,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );

        let bodies_pipeline = make_with(
            &bodies_layout,
            "bodies",
            &bodies_sh,
            "vs_body",
            "fs_body",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<BodyInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &body_attrs,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let deepsky_pipeline = make(
            "deep sky",
            &deepsky_sh,
            "vs_deepsky",
            "fs_deepsky",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<DeepSkyInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &deepsky_attrs,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        // Glows of the objects without photos: their light, added to the
        // sky's as a photo's is.
        let glows_pipeline = make(
            "deep-sky glows",
            &deepsky_sh,
            "vs_glow",
            "fs_glow",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<DeepSkyInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &deepsky_attrs,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(brighter),
        );
        // Group 2 for photos: the photo's texture and sampler.
        let photos = Photos::new(device, queue, imagery.photos, |p| {
            data.deep_sky.iter().find(|d| d.id == p.object).map(crate::scene::deep_sky_semi_major)
        });
        let photos_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("photos"),
            bind_group_layouts: &[Some(&layout), Some(&sky_gpu.layout), Some(&photos.layout)],
            immediate_size: 0,
        });
        let photos_pipeline = make_with(
            &photos_layout,
            "photos",
            &photos_sh,
            "vs_photo",
            "fs_photo",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<PhotoInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &photo_attrs,
            })],
            tri_list,
            Some(brighter),
        );
        let dynamic = |label: &str, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (size * MAX_BODIES) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let body_points = dynamic("planet points", size_of::<StarInstance>());
        let body_discs = dynamic("body discs", size_of::<BodyInstance>());

        // Brightest first, so a frame draws only the stars its limit can
        // show: a prefix of the buffer. The catalogue is stored so; sorting
        // a copy here keeps that true of any file.
        let mut by_brightness: Vec<&sky_catalog::Star> = data.catalog.stars.iter().collect();
        by_brightness.sort_by(|a, b| a.vmag.total_cmp(&b.vmag));
        let star_mags: Vec<f32> = by_brightness.iter().map(|s| s.vmag).collect();
        let star_data: Vec<StarInstance> = by_brightness
            .into_iter()
            .map(|s| {
                let rgb = bv_to_rgb(s.bv).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                StarInstance {
                    dir: s.dir,
                    vmag: s.vmag,
                    vel: s.vel,
                    plx: s.parallax_rad() as f32,
                    color: u32::from_le_bytes([rgb[0], rgb[1], rgb[2], 255]),
                }
            })
            .collect();

        let index = data.hip_index();
        let mut segment_data: Vec<SegmentInstance> = data
            .constellations
            .iter()
            .flat_map(|c| &c.lines)
            .flat_map(|line| line.windows(2))
            .filter_map(|pair| {
                let a = &data.catalog.stars[*index.get(&pair[0])?];
                let b = &data.catalog.stars[*index.get(&pair[1])?];
                Some(SegmentInstance {
                    a_dir: a.dir,
                    a_vel: a.vel,
                    b_dir: b.dir,
                    b_vel: b.vel,
                    plx: [a.parallax_rad() as f32, b.parallax_rad() as f32],
                    kind: SEGMENT_FIGURE,
                    start: 0.0,
                })
            })
            .collect();
        if let Some(boundaries) = &data.boundaries {
            for arc in boundaries.arcs() {
                let points = boundaries.arc_points(arc, BOUNDARY_TOLERANCE);
                let mut start = 0.0;
                for pair in points.windows(2) {
                    segment_data.push(SegmentInstance {
                        a_dir: pair[0].to_f32(),
                        a_vel: [0.0; 3],
                        b_dir: pair[1].to_f32(),
                        b_vel: [0.0; 3],
                        plx: [0.0; 2],
                        kind: SEGMENT_BOUNDARY,
                        start: start as f32,
                    });
                    start += pair[0].angle_to(pair[1]);
                }
            }
        }

        let stars = buffer_with(device, "stars", &star_data);
        let segments = buffer_with(device, "constellation figures and boundaries", &segment_data);
        let with_photo: std::collections::HashSet<&str> = imagery.photos.iter().map(|p| p.object.as_str()).collect();
        let deepsky_data: Vec<DeepSkyInstance> =
            data.deep_sky.iter().map(|d| DeepSkyInstance::new(d, with_photo.contains(d.id.as_str()))).collect();
        // A buffer may not be empty: one invisible object stands in.
        let deepsky = if deepsky_data.is_empty() {
            buffer_with(device, "deep sky", &[DeepSkyInstance::zeroed()])
        } else {
            buffer_with(device, "deep sky", &deepsky_data)
        };

        let (labels, labels_problem) = match LabelSet::new(data, pixel_ratio, label_font) {
            Ok(set) => (Some(Self::create_labels(device, queue, format, &layout, set)), None),
            Err(e) => (None, Some(e)),
        };

        Self {
            uniforms,
            bind_group,
            label_uniforms,
            label_group,
            lighting,
            sky: sky_gpu,
            background,
            overlay,
            stars_pipeline,
            deepsky_pipeline,
            glows_pipeline,
            deepsky,
            deepsky_count: deepsky_data.len() as u32,
            photos_pipeline,
            photos,
            figures_pipeline,
            bodies_pipeline,
            surfaces,
            stars,
            body_points,
            body_discs,
            star_mags,
            segments,
            segment_count: segment_data.len() as u32,
            labels,
            labels_problem,
        }
    }

    fn create_labels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        frame_layout: &wgpu::BindGroupLayout,
        set: LabelSet,
    ) -> Labels {
        let size = wgpu::Extent3d { width: set.atlas.width, height: set.atlas.height, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyph atlas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &set.atlas.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(set.atlas.width),
                rows_per_image: Some(set.atlas.height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Glyph quads sit on whole pixels, so nearest sampling is exact.
        let sampler =
            device.create_sampler(&wgpu::SamplerDescriptor { label: Some("glyph atlas"), ..Default::default() });
        let atlas_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glyph atlas"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glyph atlas"),
            layout: &atlas_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("labels"),
            bind_group_layouts: &[Some(frame_layout), Some(&atlas_layout)],
            immediate_size: 0,
        });
        let module = shader(device, "labels.wgsl", &[include_str!("shaders/labels.wgsl")]);
        let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Unorm8x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("labels"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_glyph"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<GlyphInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_glyph"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let capacity = set.max_glyphs();
        let glyphs = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("label glyphs"),
            size: (capacity.max(1) * size_of::<GlyphInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Labels { set, pipeline, bind_group, glyphs, capacity }
    }

    /// Works out everything this frame draws: the light of the sky,
    /// uniforms, labels, and the Sun, Moon and planets.
    pub fn prepare(&self, scene: &Scene, size: (u32, u32), pixel_ratio: f64) -> DrawList {
        self.prepare_scaled(scene, size, pixel_ratio, size)
    }

    /// As `prepare`, for a window of `size` whose sky is drawn at
    /// `sky_size` (smaller, for speed) and then stretched to fit. The
    /// labels are laid out for the full window, for `render_labels` to draw
    /// sharp over the stretched sky.
    pub fn prepare_scaled(&self, scene: &Scene, size: (u32, u32), pixel_ratio: f64, sky_size: (u32, u32)) -> DrawList {
        let light = self.lighting.light(scene, f64::from(size.0.max(1)) / f64::from(size.1.max(1)));
        let sky = |enu| self.lighting.sky_luminance(enu);
        let glyphs = self.labels.as_ref().map_or_else(Vec::new, |l| l.set.frame_glyphs(scene, size, &sky));
        let label_frame = (sky_size != size).then(|| build_uniforms(scene, size, pixel_ratio, &light));
        let pixel_ratio = pixel_ratio * f64::from(sky_size.0) / f64::from(size.0.max(1));
        let size = sky_size;
        let bodies = body_instances(scene, size, pixel_ratio, &light, &self.lighting, &self.surfaces);
        let (disc_bodies, discs) = bodies.discs.into_iter().map(|(body, _, disc)| (body, disc)).unzip();
        let points_behind = bodies.points.len();
        let mut points = bodies.points;
        points.extend(bodies.front);
        DrawList {
            uniforms: build_uniforms(scene, size, pixel_ratio, &light),
            stars: if scene.toggles.stars {
                self.stars_brighter_than(scene.camera.magnitude_limit() as f32)
            } else {
                0
            },
            deep_sky: scene.toggles.deep_sky,
            photos: self.photos.visible(scene, size, pixel_ratio),
            glyphs,
            discs,
            disc_bodies,
            points,
            points_behind,
            label_frame,
        }
    }

    /// How many stars are brighter than `limit`. The star shader never
    /// shows a star at or past the field's limit (extinction and the sky
    /// only make stars fainter, and the eye's limit is capped by it), so
    /// the rest need not be drawn at all. In a wide view that is about
    /// 5,000 of the 118,000.
    fn stars_brighter_than(&self, limit: f32) -> u32 {
        self.star_mags.partition_point(|&m| m < limit) as u32
    }

    pub fn render(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        list: &DrawList,
    ) {
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&list.uniforms));
        let glyphs = &list.glyphs;
        let glyph_count = match &self.labels {
            Some(l) if !glyphs.is_empty() => {
                let n = glyphs.len().min(l.capacity);
                queue.write_buffer(&l.glyphs, 0, bytemuck::cast_slice(&glyphs[..n]));
                n as u32
            }
            _ => 0,
        };
        let points = &list.points[..list.points.len().min(MAX_BODIES)];
        let discs = &list.discs[..list.discs.len().min(MAX_BODIES)];
        if !points.is_empty() {
            queue.write_buffer(&self.body_points, 0, bytemuck::cast_slice(points));
        }
        if !discs.is_empty() {
            queue.write_buffer(&self.body_discs, 0, bytemuck::cast_slice(discs));
        }
        let photos: Vec<PhotoInstance> = list.photos.iter().map(|(_, p)| *p).collect();
        if !photos.is_empty() {
            queue.write_buffer(&self.photos.instances, 0, bytemuck::cast_slice(&photos));
        }
        // The sky-view table first: the main pass reads it.
        self.sky.draw(encoder, &self.bind_group);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_bind_group(1, &self.sky.group, &[]);

        pass.set_pipeline(&self.background);
        pass.draw(0..3, 0..1);

        // Photos, and the glows of objects without one, lie on the sky,
        // under everything else.
        if self.deepsky_count > 0 {
            pass.set_pipeline(&self.glows_pipeline);
            pass.set_vertex_buffer(0, self.deepsky.slice(..));
            pass.draw(0..4, 0..self.deepsky_count);
        }
        if !photos.is_empty() {
            pass.set_pipeline(&self.photos_pipeline);
            pass.set_vertex_buffer(0, self.photos.instances.slice(..));
            for (k, (i, _)) in list.photos.iter().enumerate() {
                pass.set_bind_group(2, self.photos.group(*i), &[]);
                pass.draw(0..crate::photos::VERTICES, k as u32..k as u32 + 1);
            }
        }

        if self.segment_count > 0 {
            pass.set_pipeline(&self.figures_pipeline);
            pass.set_vertex_buffer(0, self.segments.slice(..));
            pass.draw(0..6 * FIGURE_PIECES, 0..self.segment_count);
        }

        pass.set_pipeline(&self.stars_pipeline);
        if list.stars > 0 {
            pass.set_vertex_buffer(0, self.stars.slice(..));
            pass.draw(0..4, 0..list.stars);
        }
        let behind = list.points_behind.min(points.len()) as u32;
        if behind > 0 {
            pass.set_vertex_buffer(0, self.body_points.slice(..));
            pass.draw(0..4, 0..behind);
        }

        // Deep-sky symbols over the stars, under the discs.
        if list.deep_sky && self.deepsky_count > 0 {
            pass.set_pipeline(&self.deepsky_pipeline);
            pass.set_vertex_buffer(0, self.deepsky.slice(..));
            pass.draw(0..4, 0..self.deepsky_count);
        }

        // Discs after the stars, so the Moon hides the stars behind it; one
        // at a time, each with its own map, farthest first.
        if !discs.is_empty() {
            pass.set_pipeline(&self.bodies_pipeline);
            pass.set_vertex_buffer(0, self.body_discs.slice(..));
            for (i, body) in list.disc_bodies.iter().take(discs.len()).enumerate() {
                pass.set_bind_group(2, self.surfaces.group(*body), &[]);
                pass.draw(0..4, i as u32..i as u32 + 1);
            }
        }
        // Moons in front of their planet, over its disc.
        if points.len() as u32 > behind {
            pass.set_pipeline(&self.stars_pipeline);
            pass.set_vertex_buffer(0, self.body_points.slice(..));
            pass.draw(0..4, behind..points.len() as u32);
        }

        pass.set_pipeline(&self.overlay);
        pass.draw(0..3, 0..1);

        if let Some(labels) = &self.labels
            && glyph_count > 0
            && list.label_frame.is_none()
        {
            pass.set_pipeline(&labels.pipeline);
            pass.set_bind_group(1, &labels.bind_group, &[]);
            pass.set_vertex_buffer(0, labels.glyphs.slice(..));
            pass.draw(0..4, 0..glyph_count);
        }
    }

    /// Draws the labels over `target`, the full window, keeping what is
    /// there: for a list from `prepare_scaled` whose sky was drawn smaller
    /// and stretched. Does nothing otherwise (`render` drew them). Call
    /// after `render`, which uploads them.
    pub fn render_labels(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        list: &DrawList,
    ) {
        let (Some(labels), Some(frame)) = (&self.labels, &list.label_frame) else { return };
        let count = list.glyphs.len().min(labels.capacity) as u32;
        if count == 0 {
            return;
        }
        queue.write_buffer(&self.label_uniforms, 0, bytemuck::bytes_of(frame));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("labels"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&labels.pipeline);
        pass.set_bind_group(0, &self.label_group, &[]);
        pass.set_bind_group(1, &labels.bind_group, &[]);
        pass.set_vertex_buffer(0, labels.glyphs.slice(..));
        pass.draw(0..4, 0..count);
    }
}

/// Hermite step from 0 at `a` to 1 at `b`.
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The point drawn for a body or moon while its disc is small, in its
/// colour, fainter by five magnitudes as the disc takes over (`fade`).
fn point(astrometric: sky_core::Vec3, magnitude: f64, fade: f64, rgb: [f32; 3]) -> StarInstance {
    let c = rgb.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
    StarInstance {
        dir: astrometric.to_f32(),
        vmag: (magnitude + 5.0 * fade) as f32,
        vel: [0.0; 3],
        plx: 0.0,
        color: u32::from_le_bytes([c[0], c[1], c[2], 255]),
    }
}

/// The Sun's radius, km, for the penumbrae of moons' shadows.
const SUN_RADIUS_KM: f64 = 695_700.0;
/// Shadows a planet can show at once.
const CASTERS: usize = 4;

/// What one frame draws of the Sun, Moon, planets and moons: discs
/// farthest first (each with the body whose map it uses, if any), points
/// drawn before the discs, and points of moons in front of their planet,
/// drawn after.
struct Bodies {
    discs: Vec<(Option<Body>, f64, BodyInstance)>,
    points: Vec<StarInstance>,
    front: Vec<StarInstance>,
}

/// Every body is also drawn as a bright star-like point while its disc is
/// small, so a Moon four pixels wide still outshines everything around it,
/// as it does in the sky. A planet's point gives way to its disc between
/// 1.5 and 4 pixels; the Sun and Moon are always discs, and their points
/// fade out between 4 and 16 pixels. Moons of the planets are points that
/// become discs as a planet's do.
fn body_instances(
    scene: &Scene,
    size: (u32, u32),
    pixel_ratio: f64,
    light: &SkyLight,
    lighting: &SkyLighting,
    surfaces: &Surfaces,
) -> Bodies {
    let proj = scene.projector(size);
    let frame = scene.frame;
    let mut out = Bodies { discs: Vec::new(), points: Vec::new(), front: Vec::new() };
    let through = |topocentric: sky_core::Vec3| {
        if scene.toggles.atmosphere { lighting.transmittance_seen(light.radius_km, topocentric.z) } else { [1.0; 3] }
    };
    for v in scene.bodies.iter().filter(|v| scene.shows(v.body())) {
        let body = v.body();
        let rgb = tint(body);
        let disc_px = proj.angle_to_pixels(v.observed, v.angular_radius) / pixel_ratio;
        let planet = !matches!(body, Body::Sun | Body::Moon);
        let fade = if planet { smoothstep(1.5, 4.0, disc_px) } else { smoothstep(4.0, 16.0, disc_px) };
        if fade < 1.0 {
            // A body the user has selected is always drawn, a little brighter
            // than the faintest the field shows: once you know exactly where
            // to look, as for Pluto in a large telescope, you find it.
            // The shaders dim it by the air it is seen through, as for a star.
            let selected = scene.selected == Some(crate::scene::Selection::Body(body));
            let shown = if selected {
                let up = v.observed.z.max(0.0);
                let extinction = 0.25 * (1.0 / (up + 0.025 * (-11.0 * up).exp()) - 1.0);
                v.magnitude.min(scene.camera.magnitude_limit() - 2.0 - extinction)
            } else {
                v.magnitude
            };
            out.points.push(point(v.sighting.astrometric(), shown, fade, rgb));
        }
        if fade <= 0.0 && planet {
            continue;
        }
        // A small Sun or Moon disc fades in over its bright point at night.
        // By day the point is faint (the sky hides points), and an extended
        // body is seen by its contrast with the sky, so the disc shows fully.
        let daylight = 1.0 - smoothstep(0.01, 0.044, light.exposure);
        let opacity = if planet { fade } else { smoothstep(2.0, 8.0, disc_px).max(daylight) };
        let kind = match body {
            Body::Sun => 0.0,
            Body::Moon | Body::Mercury | Body::Mars => 1.0,
            _ => 2.0,
        };
        // Luminance of the lit surface: the body's illuminance (from its
        // magnitude) spread over the lit part of its disc, then dimmed and
        // reddened by the air on the way down.
        let per_area = crate::atmosphere::surface_luminance(v);
        let map_scale = surfaces.scale(body);
        // A map brings its own colour; the luminance is then neutral.
        let colour = match body {
            Body::Sun => SUNLIGHT,
            _ if map_scale > 0.0 => [1.0; 3],
            _ => rgb.map(f64::from),
        };
        // The map's axes as the body was turned when its light left.
        let when = frame.times.tdb - v.sighting.distance() / sky_core::astrometry::C_AU_PER_DAY;
        let orientation = sky_ephem::map_orientation(body, when);
        // Turned by hand: the turn, made in view space, brought to the
        // local frame. Lit then from the front, a little from above left,
        // so the whole face shows with its relief.
        let to_view = scene.camera.enu_to_view();
        let turn = scene.turn.filter(|(b, _)| *b == body).map(|(_, r)| to_view.transpose() * r * to_view);
        let axes = orientation
            .map(|o| {
                [o.x, o.y, o.z].map(|a| turn.map_or(frame.icrs_to_enu * a, |t| t * (frame.icrs_to_enu * a)).to_f32())
            })
            .unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let toward_sun = match turn {
            Some(_) => {
                let (right, up) = (to_view.row(0), to_view.row(1));
                (-v.topocentric + (up - right) * 0.3).normalize()
            }
            None => v.toward_sun,
        };
        // Moons between the planet and the Sun, whose shadows may fall on
        // it: the largest first, in the map's axes, in equatorial radii.
        let radius_km = sky_ephem::physical::equatorial_radius_km(body);
        let sunward = (-v.sighting.from_sun).normalize();
        let mut shadows: Vec<&sky_ephem::MoonView> =
            scene.moons.iter().filter(|m| m.moon.planet() == body && m.offset_km.dot(sunward) > 0.0).collect();
        shadows.sort_by(|a, b| b.moon.radius_km().total_cmp(&a.moon.radius_km()));
        let mut casters = [[0.0f32; 4]; CASTERS];
        // Moons' shadows fall where the real Sun puts them: none when turned.
        if let Some(o) = orientation.filter(|_| turn.is_none()) {
            for (slot, m) in casters.iter_mut().zip(shadows) {
                let at = o.to_body(m.offset_km) * (1.0 / radius_km);
                *slot = [at.x as f32, at.y as f32, at.z as f32, (m.moon.radius_km() / radius_km) as f32];
            }
        }
        let sun_km = v.sighting.from_sun.length() * sky_core::astrometry::AU_KM;
        let air = through(v.topocentric);
        let (pixel, per_px_right, per_px_down) = on_screen(&proj, &frame.refraction, v.topocentric);
        out.discs.push((
            Some(body),
            v.sighting.distance(),
            BodyInstance {
                center: v.topocentric.to_f32(),
                radius: v.angular_radius as f32,
                toward_sun: toward_sun.to_f32(),
                kind,
                luminance: std::array::from_fn(|c| (colour[c] * per_area * air[c]) as f32),
                opacity: opacity as f32,
                axis_x: axes[0],
                polar: sky_ephem::polar_ratio(body) as f32,
                axis_y: axes[1],
                rings: if body == Body::Saturn { 1.0 } else { 0.0 },
                axis_z: axes[2],
                map_scale,
                casters,
                sun: [if sun_km > 0.0 { (SUN_RADIUS_KM / sun_km) as f32 } else { 0.0 }, 0.0, 0.0, 0.0],
                pixel,
                per_px_right,
                per_px_down,
            },
        ));
    }
    for m in scene.moons.iter().filter(|m| scene.shows(m.moon.planet())) {
        let rgb = m.moon.tint();
        let disc_px = proj.angle_to_pixels(m.observed, m.angular_radius) / pixel_ratio;
        let fade = smoothstep(1.5, 4.0, disc_px);
        if fade < 1.0 {
            let p = point(m.geometric.normalize(), m.seen_magnitude(), fade, rgb);
            if m.in_front { out.front.push(p) } else { out.points.push(p) }
        }
        if fade <= 0.0 {
            continue;
        }
        // Lit like the Moon: its sunlight (from its magnitude) over its lit
        // part, less any shadow of its planet.
        let lit = (1.0 + m.toward_sun.dot(-m.topocentric)) / 2.0;
        let disc = std::f64::consts::PI * m.angular_radius * m.angular_radius;
        let per_area = sky_core::scattering::illuminance_of_magnitude(m.magnitude) / (disc * lit.max(0.02)) * m.sunlit;
        let air = through(m.topocentric);
        let (pixel, per_px_right, per_px_down) = on_screen(&proj, &frame.refraction, m.topocentric);
        out.discs.push((
            None,
            m.geometric.length(),
            BodyInstance {
                center: m.topocentric.to_f32(),
                radius: m.angular_radius as f32,
                toward_sun: m.toward_sun.to_f32(),
                kind: 1.0,
                luminance: std::array::from_fn(|c| (f64::from(rgb[c]) * per_area * air[c]) as f32),
                opacity: fade as f32,
                axis_x: [1.0, 0.0, 0.0],
                polar: 1.0,
                axis_y: [0.0, 1.0, 0.0],
                rings: 0.0,
                axis_z: [0.0, 0.0, 1.0],
                map_scale: 0.0,
                casters: [[0.0; 4]; CASTERS],
                sun: [0.0; 4],
                pixel,
                per_px_right,
                per_px_down,
            },
        ));
    }
    // Farthest first, so nearer discs are drawn over farther ones.
    out.discs.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

fn buffer_with<T: Pod>(device: &wgpu::Device, label: &str, items: &[T]) -> wgpu::Buffer {
    // A zero-sized vertex buffer is invalid; keep one dummy element.
    let bytes: Vec<u8> = if items.is_empty() { vec![0; size_of::<T>()] } else { bytemuck::cast_slice(items).to_vec() };
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: &bytes,
        usage: wgpu::BufferUsages::VERTEX,
    })
}

/// Which graphics adapter to draw with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuChoice {
    /// The fastest the system offers, else Windows' software renderer.
    #[default]
    Auto,
    /// A separate graphics card.
    Discrete,
    /// The graphics built into the processor: slower, but cooler and
    /// kinder to a laptop's battery.
    Integrated,
    /// Drawing on the processor alone (WARP on Windows): slow, but works
    /// with no graphics driver at all.
    Software,
}

impl GpuChoice {
    pub const ALL: [(GpuChoice, &'static str); 4] = [
        (GpuChoice::Auto, "auto"),
        (GpuChoice::Discrete, "discrete"),
        (GpuChoice::Integrated, "integrated"),
        (GpuChoice::Software, "software"),
    ];

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, name)| *name == text).map(|(c, _)| *c)
    }

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(c, _)| *c == self).map_or("auto", |(_, name)| name)
    }

    fn device_type(self) -> Option<wgpu::DeviceType> {
        match self {
            GpuChoice::Auto => None,
            GpuChoice::Discrete => Some(wgpu::DeviceType::DiscreteGpu),
            GpuChoice::Integrated => Some(wgpu::DeviceType::IntegratedGpu),
            GpuChoice::Software => Some(wgpu::DeviceType::Cpu),
        }
    }
}

/// Every graphics adapter the system offers, as "name (backend, kind)".
pub async fn list_adapters(instance: &wgpu::Instance) -> Vec<String> {
    instance
        .enumerate_adapters(wgpu::Backends::all())
        .await
        .iter()
        .map(|a| {
            let info = a.get_info();
            format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
        })
        .collect()
}

/// Opens the adapter `choice` asks for, able to draw into `surface` if
/// one is given. Auto takes the fastest adapter, and falls back to the
/// software renderer when there is no other, so the app still starts on a
/// computer without a working graphics driver.
pub async fn open_device(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
    choice: GpuChoice,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let request = |fallback: bool| {
        instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: fallback,
            compatible_surface: surface,
            ..Default::default()
        })
    };
    let adapter = match choice.device_type() {
        None => match request(false).await {
            Ok(adapter) => adapter,
            Err(_) => request(true).await.map_err(|e| format!("no usable graphics adapter: {e}"))?,
        },
        Some(kind) => {
            let usable = |a: &wgpu::Adapter| {
                a.get_info().device_type == kind && surface.is_none_or(|s| a.is_surface_supported(s))
            };
            // The newer interfaces first: they are faster and better tested.
            let rank = |a: &wgpu::Adapter| match a.get_info().backend {
                wgpu::Backend::Vulkan | wgpu::Backend::Metal => 0,
                wgpu::Backend::Dx12 => 1,
                _ => 2,
            };
            let mut found: Vec<wgpu::Adapter> =
                instance.enumerate_adapters(wgpu::Backends::all()).await.into_iter().filter(usable).collect();
            found.sort_by_key(rank);
            match found.into_iter().next() {
                Some(adapter) => adapter,
                None if choice == GpuChoice::Software => {
                    request(true).await.map_err(|e| format!("the software renderer is not available here: {e}"))?
                }
                None => {
                    let offered = list_adapters(instance).await.join("; ");
                    return Err(format!("no {} graphics adapter here; this system offers: {offered}", choice.name()));
                }
            }
        }
    };
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("hipparchus"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("could not open the graphics device: {e}"))?;
    Ok((adapter, device, queue))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use sky_core::frames::enu_from_altaz;
    use sky_core::refraction::Atmosphere;
    use sky_core::{Observer, SkyFrame};

    /// The CPU's map from pixels back to the sky is right to a small part
    /// of a pixel at Pluto's closest, low in the sky where refraction
    /// squashes, and a step of one pixel right lands one pixel right.
    #[test]
    fn small_discs_are_placed_to_a_fraction_of_a_pixel() {
        let eop = sky_core::time::EarthOrientation::default();
        let frame = SkyFrame::new(2_451_545.0, &Observer::from_degrees(0.0, 0.0), &eop, None, None);
        let air = Refraction::new(&Atmosphere::standard(0.0));
        let c = enu_from_altaz(3f64.to_radians(), 100f64.to_radians());
        let seen = air.refract(c);
        let (alt, az) = sky_core::frames::altaz_from_enu(seen);
        let camera = Camera::from_degrees(az.to_degrees(), alt.to_degrees(), 0.12 / 3600.0);
        let proj = Projector::new(&camera, &frame, (1600, 1000), 0.0);
        let (pixel, right, down) = on_screen(&proj, &air, c);
        assert_eq!(pixel[2], 1.0);
        assert!((f64::from(pixel[0]) - 800.0).abs() < 0.05 && (f64::from(pixel[1]) - 500.0).abs() < 0.05, "{pixel:?}");
        let vec = |a: [f32; 4]| Vec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
        for (step, want) in
            [((300.0, 0.0), (1100.0, 500.0)), ((0.0, -400.0), (800.0, 100.0)), ((-250.0, 350.0), (550.0, 850.0))]
        {
            let moved = c + vec(right) * step.0 + vec(down) * step.1;
            let at = proj.enu_to_pixels(air.refract(moved.normalize())).unwrap();
            let miss = ((at.0 - want.0).powi(2) + (at.1 - want.1).powi(2)).sqrt();
            assert!(miss < 0.5, "{step:?}: {at:?}, not {want:?}");
        }
        // Behind the viewer, nothing is drawn.
        assert_eq!(on_screen(&proj, &air, -c).0[2], 0.0);
    }
}
