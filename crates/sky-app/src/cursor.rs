// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mouse pointer in red night mode. The red filter covers everything
//! the app draws, but the pointer is the system's, white, bright enough
//! to spoil eyes adapted to the dark. In red mode the app gives egui its
//! own pointer instead: the arrow, or the text beam over text, drawn in
//! the red mode's brightest red with a thin black edge, at the display's
//! scale.

use sky_ui::egui::{CursorIcon, CustomCursorImage};
use std::sync::Arc;

/// The pointer's shapes, as polygons in points (an arrow 19 points tall,
/// as the system's is at 100% scaling; a beam with 3-point strokes, so the
/// red shows inside its black edge), with the point that clicks.
const ARROW: (&[(f32, f32)], (f32, f32)) =
    (&[(1.0, 1.0), (1.0, 18.0), (5.0, 14.0), (8.0, 20.0), (10.5, 19.0), (7.5, 13.0), (13.0, 13.0)], (1.0, 1.0));
const BEAM: (&[(f32, f32)], (f32, f32)) = (
    &[
        (2.5, 1.0),
        (11.5, 1.0),
        (11.5, 4.0),
        (8.5, 4.0),
        (8.5, 16.0),
        (11.5, 16.0),
        (11.5, 19.0),
        (2.5, 19.0),
        (2.5, 16.0),
        (5.5, 16.0),
        (5.5, 4.0),
        (2.5, 4.0),
    ],
    (7.0, 10.0),
);
/// The bitmap's side, in points.
const SIDE: f32 = 21.0;
/// The black edge's width, in points.
const EDGE: f32 = 1.0;
/// Samples per pixel along each side, for smooth edges.
const SAMPLES: usize = 4;

/// The pointers made so far, so each is handed to the system once (egui
/// keeps a pointer it was given before by the bitmap's identity).
#[derive(Default)]
pub struct RedPointers {
    made: Vec<(Key, CustomCursorImage)>,
}

#[derive(Clone, Copy, PartialEq)]
struct Key {
    beam: bool,
    red: u8,
    side: u16,
}

impl RedPointers {
    /// The red pointer for what egui asks to show, at `brightness` (red
    /// mode's, 0.1 to 1) and `scale` pixels a point; none when the
    /// pointer is hidden.
    pub fn get(&mut self, icon: CursorIcon, brightness: f32, scale: f32) -> Option<CustomCursorImage> {
        if icon == CursorIcon::None {
            return None;
        }
        let key = Key {
            beam: matches!(icon, CursorIcon::Text | CursorIcon::VerticalText),
            red: (brightness.clamp(0.1, 1.0) * 255.0).round() as u8,
            side: (SIDE * scale.clamp(1.0, 4.0)).round() as u16,
        };
        if let Some((_, image)) = self.made.iter().find(|(k, _)| *k == key) {
            return Some(image.clone());
        }
        let image = draw(if key.beam { BEAM } else { ARROW }, key.red, key.side);
        // A handful at most: the two shapes, at a brightness and scale.
        if self.made.len() >= 8 {
            self.made.remove(0);
        }
        self.made.push((key, image.clone()));
        Some(image)
    }
}

/// The shape filled with `red` and edged in black, `side` pixels square,
/// as straight (not premultiplied) RGBA.
fn draw((shape, hotspot): (&[(f32, f32)], (f32, f32)), red: u8, side: u16) -> CustomCursorImage {
    let n = usize::from(side);
    let unit = f32::from(side) / SIDE;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (mut fill, mut edge) = (0usize, 0usize);
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    // The sample's place in points.
                    let px = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / unit;
                    let py = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / unit;
                    let inside = contains(shape, px, py);
                    let near = distance(shape, px, py);
                    if inside && near >= EDGE {
                        fill += 1;
                    } else if (inside && near < EDGE) || (!inside && near < EDGE / 2.0) {
                        edge += 1;
                    }
                }
            }
            let covered = fill + edge;
            if covered == 0 {
                continue;
            }
            let i = (y * n + x) * 4;
            rgba[i] = ((fill * usize::from(red)) / covered) as u8;
            rgba[i + 3] = ((covered * 255) / (SAMPLES * SAMPLES)) as u8;
        }
    }
    let at = |v: f32| ((v * unit).round() as u16).min(side - 1);
    CustomCursorImage { rgba: Arc::from(rgba), size: [side, side], hotspot: [at(hotspot.0), at(hotspot.1)] }
}

/// Even-odd: whether (x, y) is inside the polygon.
fn contains(shape: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    for (i, &(x1, y1)) in shape.iter().enumerate() {
        let (x0, y0) = shape[(i + shape.len() - 1) % shape.len()];
        if (y1 > y) != (y0 > y) && x < x0 + (y - y0) * (x1 - x0) / (y1 - y0) {
            inside = !inside;
        }
    }
    inside
}

/// The distance from (x, y) to the polygon's outline.
fn distance(shape: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let mut best = f32::INFINITY;
    for (i, &(x1, y1)) in shape.iter().enumerate() {
        let (x0, y0) = shape[(i + shape.len() - 1) % shape.len()];
        let (dx, dy) = (x1 - x0, y1 - y0);
        let t = (((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        best = best.min(((x - x0 - t * dx).powi(2) + (y - y0 - t * dy).powi(2)).sqrt());
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pointer is red inside, black at its edge, clear around it, and
    /// clicks where its shape says; it is made once and given again.
    #[test]
    fn the_red_pointers_are_red() {
        let mut pointers = RedPointers::default();
        for (icon, scale) in [(CursorIcon::Default, 1.0), (CursorIcon::Text, 1.5), (CursorIcon::PointingHand, 2.0)] {
            let image = pointers.get(icon, 0.6, scale).expect("a pointer");
            let side = (SIDE * scale).round() as u16;
            assert_eq!(image.size, [side, side]);
            assert_eq!(image.rgba.len(), usize::from(side) * usize::from(side) * 4);
            let px: Vec<&[u8; 4]> = image.rgba.as_chunks::<4>().0.iter().collect();
            assert!(px.iter().all(|p| p[1] == 0 && p[2] == 0), "nothing but red and black");
            assert!(px.iter().any(|p| p[0] == 153 && p[3] == 255), "the red is red mode's brightest, 0.6 of full");
            assert!(px.iter().any(|p| p[0] == 0 && p[3] == 255), "a black edge");
            assert_eq!(px[px.len() - 1][3], 0, "clear in the corner");
            let again = pointers.get(icon, 0.6, scale).expect("a pointer");
            assert!(Arc::ptr_eq(&image.rgba, &again.rgba), "made once");
        }
        let arrow = pointers.get(CursorIcon::Default, 0.6, 1.0).expect("arrow");
        assert_eq!(arrow.hotspot, [1, 1], "the arrow clicks at its tip");
        let beam = pointers.get(CursorIcon::Text, 0.6, 1.0).expect("beam");
        assert_eq!(beam.hotspot, [7, 10], "the beam clicks at its middle");
        assert!(pointers.get(CursorIcon::None, 0.6, 1.0).is_none(), "a hidden pointer stays hidden");
    }
}
