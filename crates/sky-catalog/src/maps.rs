// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Surface maps of the Moon and planets (docs/skydata-format.md): one PNG
//! per body in the `maps` folder of the sky data, written by
//! tools/pipeline/maps.py. Each is simple cylindrical, twice as wide as
//! tall, with planetocentric latitude from +90° at the top and east
//! longitude increasing to the right from −180° at the left edge.
//!
//! The maps are optional: a body without one is drawn as a plain disc. A
//! map that cannot be read is skipped with a warning.

use crate::DataError;
use sky_core::Body;
use std::collections::HashMap;
use std::path::Path;

pub const MAPS_DIR: &str = "maps";
/// The widest map read: 8192 × 4096 is 128 MB of pixels.
pub const MAX_MAP_WIDTH: u32 = 8192;
/// The narrowest worth drawing.
pub const MIN_MAP_WIDTH: u32 = 64;

/// One body's map: 8-bit sRGB colour, rows from the north.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceMap {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha (always 255), row by row.
    pub rgba: Vec<u8>,
}

/// The maps found, by body.
pub type SurfaceMaps = HashMap<Body, SurfaceMap>;

/// The bodies that can have a map, with the file each one's is in.
pub const MAPPED: [(Body, &str); 9] = [
    (Body::Moon, "moon.png"),
    (Body::Mercury, "mercury.png"),
    (Body::Venus, "venus.png"),
    (Body::Mars, "mars.png"),
    (Body::Jupiter, "jupiter.png"),
    (Body::Saturn, "saturn.png"),
    (Body::Uranus, "uranus.png"),
    (Body::Neptune, "neptune.png"),
    (Body::Pluto, "pluto.png"),
];

/// Every map in `dir/maps`, and a warning for each one that could not be
/// used.
pub fn load_maps(dir: &Path) -> (SurfaceMaps, Vec<String>) {
    let mut maps = SurfaceMaps::new();
    let mut warnings = Vec::new();
    for (body, file) in MAPPED {
        let path = dir.join(MAPS_DIR).join(file);
        if !path.exists() {
            continue;
        }
        let read = std::fs::read(&path).map_err(|source| DataError::Io { path: path.clone(), source });
        match read
            .and_then(|bytes| parse_map(&bytes).map_err(|message| DataError::Format { path: path.clone(), message }))
        {
            Ok(map) => {
                maps.insert(body, map);
            }
            Err(e) => warnings.push(format!("{e}; {} is drawn without its surface", body.name())),
        }
    }
    (maps, warnings)
}

/// The glow of the Milky Way (tools/pipeline/milkyway.py), in the sky-data
/// folder.
pub const MILKY_WAY_FILE: &str = "milkyway.png";

/// The Milky Way map, if the sky data holds one, and a warning if it
/// could not be used. It has the maps' shape and checks; its columns run
/// in right ascension from 180° at the left through 0° to 180° again.
pub fn load_milky_way(dir: &Path) -> (Option<SurfaceMap>, Option<String>) {
    let path = dir.join(MILKY_WAY_FILE);
    if !path.exists() {
        return (None, None);
    }
    match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| parse_map(&b)) {
        Ok(map) => (Some(map), None),
        Err(e) => (None, Some(format!("{}: {e}; the night sky is drawn without the Milky Way", path.display()))),
    }
}

/// Reads one map from PNG bytes. Refuses anything that is not an 8-bit
/// RGB or RGBA (or grey) image twice as wide as tall, within the size
/// limits, before decoding its pixels.
pub fn parse_map(bytes: &[u8]) -> Result<SurfaceMap, String> {
    decode_png(bytes, |width, height| {
        if (MIN_MAP_WIDTH..=MAX_MAP_WIDTH).contains(&width) && height.checked_mul(2) == Some(width) {
            Ok(())
        } else {
            Err(format!(
                "a map must be twice as wide as tall, {MIN_MAP_WIDTH} to {MAX_MAP_WIDTH} pixels wide; this is {width} × {height}"
            ))
        }
    })
}

/// Reads an 8-bit RGB, RGBA or grey PNG of at most MAX_MAP_WIDTH² / 2
/// pixels as RGBA, if `shape` accepts its width and height; that is asked
/// before any pixel is decoded.
pub(crate) fn decode_png(
    bytes: &[u8],
    shape: impl FnOnce(u32, u32) -> Result<(), String>,
) -> Result<SurfaceMap, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let max = MAX_MAP_WIDTH as usize;
    decoder.set_limits(png::Limits { bytes: max * max / 2 * 4 + (1 << 20) });
    let mut reader = decoder.read_info().map_err(|e| format!("not a readable PNG ({e})"))?;
    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
    };
    shape(width, height)?;
    if u64::from(width) * u64::from(height) > (max * max / 2) as u64 {
        return Err(format!("{width} × {height} is too large"));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or("the image is too large")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| format!("the image data is damaged ({e})"))?;
    let channels = match frame.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return Err("indexed colour was not expanded".into()),
    };
    let pixels = (width * height) as usize;
    let data = buf.get(..pixels * channels).ok_or("the image data is short")?;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for px in data.chunks_exact(channels) {
        let (r, g, b) = match channels {
            3 | 4 => (px[0], px[1], px[2]),
            _ => (px[0], px[0], px[0]),
        };
        rgba.extend_from_slice(&[r, g, b, 255]);
    }
    Ok(SurfaceMap { width, height, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, colour: png::ColorType, pixel: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, width, height);
            enc.set_color(colour);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let data: Vec<u8> = (0..width * height).flat_map(|_| pixel.iter().copied()).collect();
            w.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn reads_rgb_and_grey_maps() {
        let map = parse_map(&png(128, 64, png::ColorType::Rgb, &[10, 20, 30])).unwrap();
        assert_eq!((map.width, map.height, map.rgba.len()), (128, 64, 128 * 64 * 4));
        assert_eq!(&map.rgba[..4], &[10, 20, 30, 255]);
        let grey = parse_map(&png(64, 32, png::ColorType::Grayscale, &[77])).unwrap();
        assert_eq!(&grey.rgba[..4], &[77, 77, 77, 255]);
    }

    #[test]
    fn refuses_what_is_not_a_map() {
        assert!(parse_map(&png(100, 64, png::ColorType::Rgb, &[0, 0, 0])).unwrap_err().contains("twice as wide"));
        assert!(parse_map(&png(32, 16, png::ColorType::Rgb, &[0, 0, 0])).is_err(), "too small");
        assert!(parse_map(b"not a png").unwrap_err().contains("not a readable PNG"));
        let mut cut = png(128, 64, png::ColorType::Rgb, &[1, 2, 3]);
        cut.truncate(cut.len() / 2);
        assert!(parse_map(&cut).is_err());
    }

    #[test]
    fn a_missing_folder_is_no_maps() {
        let (maps, warnings) = load_maps(Path::new("no such folder"));
        assert!(maps.is_empty() && warnings.is_empty());
        assert_eq!(load_milky_way(Path::new("no such folder")), (None, None));
    }
}
