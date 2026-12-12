// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Photographs of galaxies, clusters and nebulae (docs/skydata-format.md),
//! written by tools/pipeline/photos.py: `photos.tsv` says where each one
//! lies on the sky and how bright to show it, and `photos/<image>.png`
//! holds its pixels.
//!
//! The photos are optional: without them each object is a chart symbol. A
//! row or image that cannot be used is skipped with a warning.

use crate::maps::{SurfaceMap, decode_png};
use crate::{DataError, MAX_TEXT_FILE_BYTES, read_capped};
use sky_core::Vec3;
use std::path::Path;

pub const PHOTOS_FILE: &str = "photos.tsv";
pub const PHOTOS_DIR: &str = "photos";
/// The longest side read: the pipeline writes 1024.
pub const MAX_PHOTO_SIDE: u32 = 4096;
/// The most photos read.
const MAX_PHOTOS: usize = 2000;

/// One photograph and where it lies on the sky.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    /// The archive's name for the image: "eso0926a".
    pub image: String,
    /// The object it shows, as the deep-sky catalogue names it: "NGC 6611".
    pub object: String,
    /// The point the image is projected from (gnomonic), ICRS unit vector.
    pub centre: Vec3,
    /// Where that point is in the image, pixels from the top-left corner.
    pub pixel: [f64; 2],
    /// Radians on the tangent plane, east and north, per pixel right and
    /// down.
    pub matrix: [[f64; 2]; 2],
    /// The object's mean surface brightness, magnitudes per square
    /// arcsecond, over its catalogue ellipse...
    pub surface: f64,
    /// ...where the mean of each pixel's linear luminance (0 to 1) taken to
    /// the power `stretch` is `mean`. The power undoes the stretch the photo
    /// was published with.
    pub stretch: f64,
    pub mean: f64,
    /// Who took and processed it, as the archive gives it.
    pub credit: String,
    pub licence: String,
    /// The archive's page for the image.
    pub page: String,
    /// The pixels; empty until loaded.
    pub map: SurfaceMap,
}

impl Photo {
    /// East and north at the tangent point.
    pub fn axes(&self) -> (Vec3, Vec3) {
        let pole = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
        let mut east = pole.cross(self.centre);
        if east.length() < 1e-9 {
            east = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
        }
        let east = east.normalize();
        (east, self.centre.cross(east))
    }

    /// The direction (ICRS) seen at a point of the image, in pixels from its
    /// top-left corner.
    pub fn direction(&self, x: f64, y: f64) -> Vec3 {
        let (east, north) = self.axes();
        let (dx, dy) = (x - self.pixel[0], y - self.pixel[1]);
        let m = &self.matrix;
        let xi = m[0][0] * dx + m[0][1] * dy;
        let eta = m[1][0] * dx + m[1][1] * dy;
        (self.centre + east * xi + north * eta).normalize()
    }

    /// The pixel showing an ICRS direction, if it is in front of the image's
    /// tangent plane (it may lie outside the image).
    pub fn pixel_of(&self, dir: Vec3) -> Option<[f64; 2]> {
        let (east, north) = self.axes();
        let c = dir.dot(self.centre);
        if c <= 1e-6 {
            return None;
        }
        let (xi, eta) = (dir.dot(east) / c, dir.dot(north) / c);
        let m = &self.matrix;
        let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
        Some([
            self.pixel[0] + (m[1][1] * xi - m[0][1] * eta) / det,
            self.pixel[1] + (-m[1][0] * xi + m[0][0] * eta) / det,
        ])
    }

    /// Half the image's diagonal, radians: no part of it is farther than
    /// this from its middle.
    pub fn radius(&self) -> f64 {
        let (w, h) = (f64::from(self.map.width), f64::from(self.map.height));
        let middle = self.direction(w / 2.0, h / 2.0);
        [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
            .iter()
            .map(|&(x, y)| middle.angle_to(self.direction(x, y)))
            .fold(0.0, f64::max)
    }

    /// The middle of the image, ICRS.
    pub fn middle(&self) -> Vec3 {
        self.direction(f64::from(self.map.width) / 2.0, f64::from(self.map.height) / 2.0)
    }

    /// Its size, pixels.
    fn size(&self) -> (u32, u32) {
        (self.map.width, self.map.height)
    }
}

/// Every photo in `dir`, with its pixels, and a warning for each that
/// could not be used.
pub fn load_photos(dir: &Path) -> (Vec<Photo>, Vec<String>) {
    let path = dir.join(PHOTOS_FILE);
    if !path.exists() {
        return (Vec::new(), Vec::new());
    }
    let text = read_capped(&path, MAX_TEXT_FILE_BYTES).and_then(|b| {
        String::from_utf8(b).map_err(|e| DataError::Format { path: path.clone(), message: e.to_string() })
    });
    let (mut photos, mut warnings) = match text.map(|t| parse_photos(&t)) {
        Ok(Ok(parsed)) => parsed,
        Ok(Err(e)) => return (Vec::new(), vec![format!("{}: {e}; no photos are drawn", path.display())]),
        Err(e) => return (Vec::new(), vec![format!("{e}; no photos are drawn")]),
    };
    // Decoding is most of the time: spread it over the cores.
    let folder = dir.join(PHOTOS_DIR);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let chunk = photos.len().div_ceil(threads).max(1);
    let results: Vec<Result<SurfaceMap, String>> = std::thread::scope(|s| {
        let jobs: Vec<_> = photos
            .chunks(chunk)
            .map(|part| {
                let folder = &folder;
                s.spawn(move || part.iter().map(|p| read_photo(folder, p)).collect::<Vec<_>>())
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    let mut kept = Vec::with_capacity(photos.len());
    for (mut photo, result) in photos.drain(..).zip(results) {
        match result {
            Ok(map) => {
                photo.map = map;
                kept.push(photo);
            }
            Err(e) => warnings.push(format!("{e}; {} is drawn without its photo", photo.object)),
        }
    }
    (kept, warnings)
}

/// One photo's pixels, checked against the size its row gives.
fn read_photo(folder: &Path, photo: &Photo) -> Result<SurfaceMap, String> {
    let path = folder.join(format!("{}.png", photo.image));
    let (w, h) = photo.size();
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_png(&bytes, |width, height| {
        if (width, height) == (w, h) {
            Ok(())
        } else {
            Err(format!("the image is {width} × {height}; photos.tsv says {w} × {h}"))
        }
    })
    .map_err(|e| format!("{}: {e}", path.display()))
}

const COLUMNS: [&str; 18] = [
    "image", "object", "width", "height", "ra", "dec", "cx", "cy", "m00", "m01", "m10", "m11", "surface", "stretch",
    "mean", "credit", "licence", "page",
];

/// The rows of `photos.tsv`, without pixels, and a warning for each row
/// skipped. Fails only if the file is not a photo list at all.
pub fn parse_photos(text: &str) -> Result<(Vec<Photo>, Vec<String>), String> {
    let mut lines = text.lines().enumerate().filter(|(_, l)| !l.starts_with('#') && !l.trim().is_empty());
    let header: Vec<&str> = lines.next().ok_or("no header")?.1.split('\t').collect();
    if header != COLUMNS {
        return Err(format!("the columns are not {}", COLUMNS.join(", ")));
    }
    let (mut photos, mut warnings) = (Vec::new(), Vec::new());
    for (n, line) in lines {
        if photos.len() >= MAX_PHOTOS {
            warnings.push(format!("photos.tsv: more than {MAX_PHOTOS} photos; the rest are skipped"));
            break;
        }
        match parse_row(line) {
            Ok(p) if photos.iter().any(|q: &Photo| q.image == p.image) => {
                warnings.push(format!("photos.tsv line {}: {} is listed twice", n + 1, p.image));
            }
            Ok(p) => photos.push(p),
            Err(e) => warnings.push(format!("photos.tsv line {}: {e}", n + 1)),
        }
    }
    Ok((photos, warnings))
}

fn parse_row(line: &str) -> Result<Photo, String> {
    let f: Vec<&str> = line.split('\t').collect();
    if f.len() != COLUMNS.len() {
        return Err(format!("{} fields, expected {}", f.len(), COLUMNS.len()));
    }
    let image = f[0];
    // It names a file: nothing that could lead out of the folder.
    if image.is_empty()
        || image.len() > 64
        || !image.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("{image:?} is not an image name"));
    }
    let number = |i: usize| -> Result<f64, String> {
        f[i].parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{} is not a number", COLUMNS[i]))
    };
    let side = |i: usize| -> Result<u32, String> {
        f[i].parse::<u32>()
            .ok()
            .filter(|v| (1..=MAX_PHOTO_SIDE).contains(v))
            .ok_or_else(|| format!("{} must be 1 to {MAX_PHOTO_SIDE} pixels", COLUMNS[i]))
    };
    let (width, height) = (side(2)?, side(3)?);
    let (ra, dec) = (number(4)?, number(5)?);
    if !(-90.0..=90.0).contains(&dec) {
        return Err("dec is out of range".into());
    }
    let deg = |i: usize| number(i).map(f64::to_radians);
    let matrix = [[deg(8)?, deg(9)?], [deg(10)?, deg(11)?]];
    let det = matrix[0][0] * matrix[1][1] - matrix[0][1] * matrix[1][0];
    let scale = det.abs().sqrt();
    // From a thousandth of an arcsecond to a degree per pixel.
    if !(4.8e-9..=0.0175).contains(&scale) {
        return Err("the scale is not a photo's".into());
    }
    let (surface, stretch, mean) = (number(12)?, number(13)?, number(14)?);
    if !(5.0..=30.0).contains(&surface) {
        return Err("surface brightness is out of range".into());
    }
    if !(0.5..=4.0).contains(&stretch) {
        return Err("stretch is out of range".into());
    }
    if !(mean > 0.0 && mean <= 1.0) {
        return Err("mean is out of range".into());
    }
    let text = |i: usize| -> Result<String, String> {
        let t = f[i].trim();
        if t.is_empty() { Err(format!("{} is empty", COLUMNS[i])) } else { Ok(t.to_string()) }
    };
    Ok(Photo {
        image: image.to_string(),
        object: text(1)?,
        centre: Vec3::from_spherical(ra.to_radians(), dec.to_radians()),
        pixel: [number(6)?, number(7)?],
        matrix,
        surface,
        stretch,
        mean,
        credit: text(15)?,
        licence: text(16)?,
        page: text(17)?,
        map: SurfaceMap { width, height, rgba: Vec::new() },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = "eso0926a\tNGC 6611\t1024\t1024\t274.70004\t-13.819953\t511.5\t511.5\t\
        -5.2e-04\t0\t0\t-5.2e-04\t23.32\t2.00\t0.08\tESO\tCC BY 4.0\thttps://www.eso.org/public/images/eso0926a/";

    fn list(rows: &[&str]) -> String {
        format!("# comment\n{}\n{}\n", COLUMNS.join("\t"), rows.join("\n"))
    }

    #[test]
    fn reads_a_row() {
        let (photos, warnings) = parse_photos(&list(&[ROW])).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let p = &photos[0];
        assert_eq!((p.image.as_str(), p.object.as_str(), p.credit.as_str()), ("eso0926a", "NGC 6611", "ESO"));
        assert_eq!((p.map.width, p.map.height), (1024, 1024));
        // The tangent point is where the row says, and pixel and direction
        // undo each other.
        let (ra, dec) = p.direction(511.5, 511.5).to_spherical();
        assert!((ra.to_degrees() - 274.70004).abs() < 1e-9 && (dec.to_degrees() + 13.819953).abs() < 1e-9);
        let corner = p.direction(0.0, 0.0);
        let back = p.pixel_of(corner).unwrap();
        assert!(back[0].abs() < 1e-6 && back[1].abs() < 1e-6, "{back:?}");
        // East is to the left, north up: the top-left corner is east and
        // north of the middle.
        let (east, north) = p.axes();
        assert!(corner.dot(east) > 0.0 && corner.dot(north) > 0.0);
        assert!((p.radius().to_degrees() - 1024.0 * 5.2e-4 / 2.0_f64.sqrt()).abs() < 1e-3);
    }

    #[test]
    fn skips_rows_that_cannot_be_used() {
        let bad_name = ROW.replacen("eso0926a", "../x", 1);
        let bad_scale = ROW.replace("-5.2e-04", "0");
        let bad_mean = ROW.replace("\t0.08\t", "\t0\t");
        let short = "eso1\tNGC 1";
        let (photos, warnings) = parse_photos(&list(&[&bad_name, &bad_scale, &bad_mean, short, ROW, ROW])).unwrap();
        assert_eq!(photos.len(), 1);
        assert_eq!(warnings.len(), 5, "{warnings:?}");
        assert!(parse_photos("image\tobject\n").is_err());
    }

    #[test]
    fn a_missing_file_is_no_photos() {
        let (photos, warnings) = load_photos(Path::new("no such folder"));
        assert!(photos.is_empty() && warnings.is_empty());
    }
}
