// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text labels: the Sun, Moon and planets, star names, constellation names
//! and compass points.
//!
//! Glyphs are rasterised once, from the font the app passes in, into an
//! atlas, and every label is laid out once. Each frame the anchors are projected on the
//! CPU (a few hundred at most), labels are taken in priority order, and
//! any that would overlap one already placed is dropped.

use crate::atmosphere::visible_limit;
use crate::scene::{DEEP_SKY_MIN_RADIUS, Scene, Selection, deep_sky_headroom, deep_sky_semi_major};
use bytemuck::{Pod, Zeroable};
use sky_catalog::SkyData;
use sky_core::frames::enu_from_altaz;
use sky_core::{Body, Moon, Vec3};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Logical pixel size of label text.
const TEXT_PX: f32 = 13.0;
/// Empty space kept around each label, logical pixels.
const LABEL_MARGIN: f32 = 2.0;
/// A star gets a label only if it is this many magnitudes brighter than
/// the faintest visible against the sky behind it, so the label never
/// marks a star too faint to make out.
const LABEL_HEADROOM: f64 = 0.3;

const STAR_COLOR: [u8; 4] = [205, 212, 230, 215];
const SELECTED_COLOR: [u8; 4] = [242, 200, 110, 255];
const CONSTELLATION_COLOR: [u8; 4] = [95, 135, 215, 200];
const BODY_COLOR: [u8; 4] = [232, 214, 176, 235];
/// Moons are named a little fainter than their planets.
const MOON_COLOR: [u8; 4] = [200, 190, 165, 215];
const DEEP_SKY_COLOR: [u8; 4] = [188, 194, 210, 200];
/// Deep-sky objects fainter than this get no label of their own (they
/// are still labelled when selected).
const DEEP_SKY_LABEL_LIMIT: f32 = 11.0;

#[derive(Clone, Copy)]
struct Glyph {
    /// u0, v0, u1, v1 in the atlas.
    uv: [f32; 4],
    size: [f32; 2],
    /// Bitmap top-left relative to the pen on the baseline, y down.
    offset: [f32; 2],
    advance: f32,
}

pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    glyphs: HashMap<char, Glyph>,
    ascent: f32,
    descent: f32,
}

impl Atlas {
    /// Rasterises `chars` at `px` and packs them into rows ("shelves").
    fn build(font: &fontdue::Font, px: f32, chars: &BTreeSet<char>) -> Self {
        let width = 512u32;
        let rasters: Vec<(char, fontdue::Metrics, Vec<u8>)> = chars
            .iter()
            .map(|&c| {
                let (m, bmp) = font.rasterize(c, px);
                (c, m, bmp)
            })
            .collect();

        let (mut x, mut y, mut row_h) = (1u32, 1u32, 0u32);
        let mut places = Vec::with_capacity(rasters.len());
        for (_, m, _) in &rasters {
            let (w, h) = (m.width as u32, m.height as u32);
            if x + w + 1 > width {
                x = 1;
                y += row_h + 1;
                row_h = 0;
            }
            places.push((x, y));
            x += w + 1;
            row_h = row_h.max(h);
        }
        let height = (y + row_h + 1).next_power_of_two().max(16);

        let mut pixels = vec![0u8; (width * height) as usize];
        let mut glyphs = HashMap::new();
        for ((c, m, bmp), (gx, gy)) in rasters.iter().zip(places) {
            for row in 0..m.height {
                let dst = ((gy as usize + row) * width as usize) + gx as usize;
                pixels[dst..dst + m.width].copy_from_slice(&bmp[row * m.width..(row + 1) * m.width]);
            }
            let (w, h) = (m.width as f32, m.height as f32);
            glyphs.insert(
                *c,
                Glyph {
                    uv: [
                        gx as f32 / width as f32,
                        gy as f32 / height as f32,
                        (gx as f32 + w) / width as f32,
                        (gy as f32 + h) / height as f32,
                    ],
                    size: [w, h],
                    offset: [m.xmin as f32, -(m.ymin as f32 + h)],
                    advance: m.advance_width,
                },
            );
        }
        let line = font.horizontal_line_metrics(px);
        Self {
            width,
            height,
            pixels,
            glyphs,
            ascent: line.map_or(px * 0.8, |l| l.ascent),
            descent: line.map_or(-px * 0.2, |l| l.descent),
        }
    }
}

/// One glyph on screen. Mirrors `GlyphIn` in labels.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GlyphInstance {
    /// Top-left, pixels, y down.
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    /// Text starts at the offset point, centred vertically on it.
    Left,
    /// Text is centred on the offset point.
    Centre,
}

#[derive(Clone, Copy)]
struct PlacedGlyph {
    offset: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
}

/// Laid-out text relative to its anchor point.
struct TextRun {
    glyphs: Vec<PlacedGlyph>,
    /// x0, y0, x1, y1 relative to the anchor, pixels, y down.
    bbox: [f32; 4],
}

enum Anchor {
    Sky {
        dir: Vec3,
        vel: Vec3,
    },
    Horizon(Vec3),
    /// Placed each frame just outside the body's disc.
    Body(Body),
    /// Placed each frame beside the moon, once it is clear of its planet.
    Moon(Moon),
    /// Placed each frame just outside the object's symbol; an index into
    /// the deep-sky objects.
    DeepSky(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Star {
        hip: u32,
        mag: f32,
    },
    Constellation,
    Compass,
    Body,
    Moon,
    /// Messier objects are named whenever they are drawn.
    DeepSky {
        index: usize,
        mag: f32,
        messier: bool,
    },
}

struct Label {
    anchor: Anchor,
    kind: Kind,
    run: TextRun,
    color: u32,
}

pub struct LabelSet {
    font: fontdue::Font,
    px: f32,
    pixel_ratio: f32,
    pub atlas: Atlas,
    labels: Vec<Label>,
}

/// Most glyphs one frame can need: every label plus a selected-star label.
const SELECTED_GLYPHS: usize = 48;

impl LabelSet {
    /// `font` is a TrueType or OpenType file.
    pub fn new(data: &SkyData, pixel_ratio: f64, font: &[u8]) -> Result<Self, String> {
        let font = fontdue::Font::from_bytes(font, fontdue::FontSettings::default())
            .map_err(|e| format!("the label font cannot be read ({e}), so labels are off"))?;
        let pr = pixel_ratio as f32;
        let px = (TEXT_PX * pr).round();
        let specs = label_specs(data);
        // Printable ASCII too, for labels made at run time ("HIP 12345").
        let chars: BTreeSet<char> =
            specs.iter().flat_map(|s| s.text.chars()).chain((32u8..127).map(char::from)).collect();
        let atlas = Atlas::build(&font, px, &chars);
        let mut set = Self { font, px, pixel_ratio: pr, atlas, labels: Vec::new() };
        set.labels = specs
            .into_iter()
            .map(|s| Label {
                run: set.layout(&s.text, s.align, s.offset),
                anchor: s.anchor,
                kind: s.kind,
                color: u32::from_le_bytes(s.color),
            })
            .collect();
        Ok(set)
    }

    pub fn max_glyphs(&self) -> usize {
        self.labels.iter().map(|l| l.run.glyphs.len()).sum::<usize>() + SELECTED_GLYPHS
    }

    /// Lays out `text`; `offset` is in logical pixels from the anchor.
    fn layout(&self, text: &str, align: Align, offset: (f32, f32)) -> TextRun {
        let chars: Vec<char> = text.chars().filter(|c| self.atlas.glyphs.contains_key(c)).collect();
        let kern = |i: usize| match chars.get(i + 1) {
            Some(next) => self.font.horizontal_kern(chars[i], *next, self.px).unwrap_or(0.0),
            None => 0.0,
        };
        let width: f32 = (0..chars.len()).map(|i| self.atlas.glyphs[&chars[i]].advance + kern(i)).sum();
        let (ascent, descent) = (self.atlas.ascent, self.atlas.descent);
        let (ox, oy) = (offset.0 * self.pixel_ratio, offset.1 * self.pixel_ratio);
        let left = match align {
            Align::Left => ox,
            Align::Centre => ox - width / 2.0,
        };
        let top = oy - (ascent - descent) / 2.0;
        let baseline = top + ascent;

        let mut glyphs = Vec::with_capacity(chars.len());
        let mut pen = left;
        for (i, c) in chars.iter().enumerate() {
            let g = self.atlas.glyphs[c];
            if g.size[0] > 0.0 && g.size[1] > 0.0 {
                glyphs.push(PlacedGlyph {
                    // Whole pixels keep the text sharp.
                    offset: [(pen + g.offset[0]).round(), (baseline + g.offset[1]).round()],
                    size: g.size,
                    uv: g.uv,
                });
            }
            pen += g.advance + kern(i);
        }
        TextRun { glyphs, bbox: [left, top, left + width, top + ascent - descent] }
    }

    /// The glyphs to draw this frame. `sky` gives the sky's luminance in a
    /// direction (cd/m²): what the sky hides gets no label.
    pub fn frame_glyphs(&self, scene: &Scene, size: (u32, u32), sky: &dyn Fn(Vec3) -> f64) -> Vec<GlyphInstance> {
        let (data, view) = (scene.data, scene);
        let proj = scene.projector(size);
        let years = proj.years();
        let (w, h) = (size.0 as f32, size.1 as f32);
        let star_limit = (scene.camera.star_label_limit() + scene.name_depth) as f32;
        let deep_headroom = deep_sky_headroom(scene.camera);
        // Names for the brighter of the objects drawn.
        let deep_limit = (scene.camera.magnitude_limit() + deep_headroom - 2.0 + scene.name_depth) as f32;
        let pixel_ratio = f64::from(self.pixel_ratio);
        let eye = scene.effective_sky().eye;
        let ground = scene.toggles.ground;
        // Pixel position of something seen at `enu`, unless the ground hides it.
        let place = |enu: Vec3| if ground && enu.z < 0.0 { None } else { proj.enu_to_pixels(enu) };

        // Pixel position of a body's label anchor: the right edge of its disc.
        // Like a star, a body too faint to be seen against the sky behind it
        // gets no label: Neptune in a wide field, the young Moon by day.
        let field_limit = scene.camera.magnitude_limit();
        let body_anchor = |b: Body| {
            if !scene.shows(b) {
                return None;
            }
            let v = scene.body(b)?;
            if v.magnitude > visible_limit(field_limit, sky(v.observed), eye) - LABEL_HEADROOM {
                return None;
            }
            let p = place(v.observed)?;
            Some((p.0 + proj.angle_to_pixels(v.observed, v.angular_radius), p.1))
        };

        // A moon's label anchor: beside it, once it stands clear of its
        // planet's disc, and only while it can be seen.
        let moon_anchor = |m: Moon| {
            if !scene.shows(m.planet()) {
                return None;
            }
            let v = scene.moon(m)?;
            if v.seen_magnitude() > visible_limit(field_limit, sky(v.observed), eye) - LABEL_HEADROOM {
                return None;
            }
            let p = place(v.observed)?;
            let planet = scene.body(m.planet())?;
            let q = proj.enu_to_pixels(planet.observed)?;
            let clear = proj.angle_to_pixels(planet.observed, planet.angular_radius) + 10.0 * pixel_ratio;
            if (p.0 - q.0).hypot(p.1 - q.1) < clear {
                return None;
            }
            Some((p.0 + proj.angle_to_pixels(v.observed, v.angular_radius), p.1))
        };

        // (priority, anchor in pixels, run, colour); lower priority wins.
        let mut candidates: Vec<(f32, (f32, f32), &TextRun, u32)> = Vec::new();

        let selected_deep = match view.selected {
            Some(Selection::DeepSky(i)) => Some(i),
            _ => None,
        };
        // A deep-sky object's label anchor: just outside its symbol.
        let deep_anchor = |i: usize| {
            let d = data.deep_sky.get(i)?;
            let enu = proj.observed(Vec3::from_f32(d.dir));
            let mag = f64::from(d.visual());
            let limit = visible_limit(field_limit, sky(enu), eye) + deep_headroom - LABEL_HEADROOM;
            if selected_deep != Some(i) && mag > limit {
                return None;
            }
            let p = place(enu)?;
            let r = proj.angle_to_pixels(enu, deep_sky_semi_major(d)).max(DEEP_SKY_MIN_RADIUS * pixel_ratio);
            Some((p.0 + r.min(60.0 * pixel_ratio), p.1))
        };

        let selected_body = match view.selected {
            Some(Selection::Body(b)) => Some(b),
            _ => None,
        };
        let selected_moon = match view.selected {
            Some(Selection::Moon(m)) => Some(m),
            _ => None,
        };
        let selected = match view.selected {
            Some(Selection::Star(i)) => data.catalog.stars.get(i),
            _ => None,
        };
        let selected_run = selected.map(|s| {
            let text = data.names.get(&s.hip).cloned().unwrap_or_else(|| format!("HIP {}", s.hip));
            self.layout(&text, Align::Left, (17.0, -12.0))
        });
        if let (Some(star), Some(run)) = (selected, &selected_run)
            && view.toggles.stars
            && let Some(p) = place(proj.star_observed(star))
        {
            candidates.push((-100.0, (p.0 as f32, p.1 as f32), run, u32::from_le_bytes(SELECTED_COLOR)));
        }

        for label in &self.labels {
            let priority = match label.kind {
                Kind::Compass if !ground || !view.toggles.compass => continue,
                Kind::Compass => -50.0,
                Kind::Constellation if !view.toggles.constellation_names => continue,
                Kind::Constellation => 20.0,
                Kind::Star { .. } if !view.toggles.stars || !view.toggles.star_names => continue,
                Kind::Star { hip, .. } if selected.is_some_and(|s| s.hip == hip) => continue,
                Kind::Star { mag, .. } if mag > star_limit => continue,
                Kind::Star { mag, .. } => mag,
                Kind::Body => -40.0,
                Kind::Moon => -30.0,
                Kind::DeepSky { .. } if !view.toggles.deep_sky => continue,
                Kind::DeepSky { index, .. } if selected_deep == Some(index) => -100.0,
                Kind::DeepSky { .. } if !view.toggles.deep_sky_names => continue,
                Kind::DeepSky { mag, messier: false, .. } if mag > deep_limit => continue,
                // After the stars, before the constellation names; Messier
                // objects first.
                Kind::DeepSky { mag, messier: true, .. } => 5.0 + mag,
                Kind::DeepSky { mag, .. } => 10.0 + mag,
            };
            let color = match label.anchor {
                Anchor::Body(b) if selected_body == Some(b) => u32::from_le_bytes(SELECTED_COLOR),
                // A body's name shows if names are on, or if it is selected.
                Anchor::Body(_) if !view.toggles.planet_names => continue,
                Anchor::Moon(m) if selected_moon == Some(m) => u32::from_le_bytes(SELECTED_COLOR),
                Anchor::Moon(_) if !view.toggles.planet_names => continue,
                Anchor::DeepSky(i) if selected_deep == Some(i) => u32::from_le_bytes(SELECTED_COLOR),
                _ => label.color,
            };
            let priority = if color == label.color { priority } else { -100.0 };
            let px = match &label.anchor {
                Anchor::Sky { dir, vel } => {
                    let enu = proj.observed((*dir + *vel * years).normalize());
                    // A named star is labelled only if it can be seen there:
                    // against a bright sky, only the brightest.
                    let hidden = match label.kind {
                        Kind::Star { mag, .. } => {
                            f64::from(mag) > visible_limit(field_limit, sky(enu), eye) - LABEL_HEADROOM
                        }
                        _ => false,
                    };
                    if hidden { None } else { place(enu) }
                }
                Anchor::Horizon(enu) => proj.enu_to_pixels(*enu),
                Anchor::Body(b) => body_anchor(*b),
                Anchor::Moon(m) => moon_anchor(*m),
                Anchor::DeepSky(i) => deep_anchor(*i),
            };
            let Some(p) = px else { continue };
            let p = (p.0 as f32, p.1 as f32);
            let b = label.run.bbox;
            if p.0 + b[2] < 0.0 || p.0 + b[0] > w || p.1 + b[3] < 0.0 || p.1 + b[1] > h {
                continue;
            }
            candidates.push((priority, p, &label.run, color));
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

        let margin = LABEL_MARGIN * self.pixel_ratio;
        let mut placed: Vec<[f32; 4]> = Vec::new();
        let mut out = Vec::new();
        for (_, p, run, color) in candidates {
            let (ax, ay) = (p.0.round(), p.1.round());
            let b = run.bbox;
            let rect = [ax + b[0] - margin, ay + b[1] - margin, ax + b[2] + margin, ay + b[3] + margin];
            if placed.iter().any(|r| rect[0] < r[2] && r[0] < rect[2] && rect[1] < r[3] && r[1] < rect[3]) {
                continue;
            }
            placed.push(rect);
            out.extend(run.glyphs.iter().map(|g| GlyphInstance {
                pos: [ax + g.offset[0], ay + g.offset[1]],
                size: g.size,
                uv: g.uv,
                color,
            }));
        }
        out.truncate(self.max_glyphs());
        out
    }
}

struct LabelSpec {
    text: String,
    anchor: Anchor,
    kind: Kind,
    align: Align,
    offset: (f32, f32),
    color: [u8; 4],
}

fn label_specs(data: &SkyData) -> Vec<LabelSpec> {
    let mut specs = Vec::new();
    let index = data.hip_index();

    for (hip, name) in &data.names {
        let Some(&i) = index.get(hip) else { continue };
        let s = &data.catalog.stars[i];
        specs.push(LabelSpec {
            text: name.clone(),
            anchor: Anchor::Sky { dir: Vec3::from_f32(s.dir), vel: Vec3::from_f32(s.vel) },
            kind: Kind::Star { hip: *hip, mag: s.vmag },
            align: Align::Left,
            offset: (7.0, -6.0),
            color: STAR_COLOR,
        });
    }

    // Constellation names at the mean direction of each figure's stars.
    for c in &data.constellations {
        let hips: HashSet<u32> = c.lines.iter().flatten().copied().collect();
        let name = &c.name;
        let stars: Vec<_> = hips.iter().filter_map(|h| index.get(h)).map(|&i| &data.catalog.stars[i]).collect();
        if stars.is_empty() {
            continue;
        }
        let sum = stars.iter().fold(Vec3::default(), |a, s| a + Vec3::from_f32(s.dir));
        let vel = stars.iter().fold(Vec3::default(), |a, s| a + Vec3::from_f32(s.vel)) * (1.0 / stars.len() as f64);
        specs.push(LabelSpec {
            text: name.to_string(),
            anchor: Anchor::Sky { dir: sum.normalize(), vel },
            kind: Kind::Constellation,
            align: Align::Centre,
            offset: (0.0, 0.0),
            color: CONSTELLATION_COLOR,
        });
    }

    // Galaxies, clusters and nebulae: the Messier number ("M31"), else a
    // common name, else the designation of the brighter ones.
    for (index, d) in data.deep_sky.iter().enumerate() {
        let mag = d.visual();
        let text = match (d.messier, d.names.first()) {
            (Some(m), _) => format!("M{m}"),
            (None, Some(name)) => name.clone(),
            (None, None) if mag <= DEEP_SKY_LABEL_LIMIT => d.id.clone(),
            (None, None) => continue,
        };
        specs.push(LabelSpec {
            text,
            anchor: Anchor::DeepSky(index),
            kind: Kind::DeepSky { index, mag, messier: d.messier.is_some() },
            align: Align::Left,
            offset: (4.0, -6.0),
            color: DEEP_SKY_COLOR,
        });
    }

    // The Sun, Moon and planets, just right of their discs.
    for body in Body::IN_THE_SKY {
        specs.push(LabelSpec {
            text: body.name().to_string(),
            anchor: Anchor::Body(body),
            kind: Kind::Body,
            align: Align::Left,
            offset: (7.0, -6.0),
            color: BODY_COLOR,
        });
    }

    // The planets' major moons, just right of them.
    for moon in Moon::ALL {
        specs.push(LabelSpec {
            text: moon.name().to_string(),
            anchor: Anchor::Moon(moon),
            kind: Kind::Moon,
            align: Align::Left,
            offset: (5.0, -5.0),
            color: MOON_COLOR,
        });
    }

    // Compass points, standing just above the horizon ticks.
    for (i, text) in ["N", "NE", "E", "SE", "S", "SW", "W", "NW"].iter().enumerate() {
        let color = match i {
            0 => [235, 95, 80, 255],
            _ if i % 2 == 0 => [205, 210, 222, 255],
            _ => [130, 137, 150, 220],
        };
        specs.push(LabelSpec {
            text: text.to_string(),
            anchor: Anchor::Horizon(enu_from_altaz(0.0, (i as f64 * 45.0).to_radians())),
            kind: Kind::Compass,
            align: Align::Centre,
            offset: (0.0, -30.0),
            color,
        });
    }
    specs
}
