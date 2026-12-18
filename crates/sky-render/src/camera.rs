// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The camera and the projection, on the CPU.
//!
//! Projection is stereographic about the view direction, which keeps star
//! patterns undistorted locally and works up to very wide fields. View
//! space has x right, y up and the view direction along −z. The shaders
//! (common.wgsl) use the same projection; `Projector` mirrors it for
//! picking and label placement.

use sky_core::frames::enu_from_altaz;
use sky_core::{Mat3, SkyFrame, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The narrowest field for the sky: ten arcseconds, so that even a small
/// Mars (it can be under 4″ across) fills much of the screen, and Jupiter
/// overflows it. Closer than this only for a smaller planet, to its disc.
pub const MIN_FOV_DEG: f64 = 10.0 / 3600.0;
/// The narrowest field there is: a twentieth of an arcsecond, with room
/// for Pluto's disc, a tenth of an arcsecond across, to fill the view.
pub const CLOSEST_FOV_DEG: f64 = 0.05 / 3600.0;
pub const MAX_FOV_DEG: f64 = 200.0;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Radians from north through east.
    pub azimuth: f64,
    /// Radians above the horizon.
    pub altitude: f64,
    /// Vertical field of view, radians.
    pub fov: f64,
}

impl Camera {
    pub fn from_degrees(azimuth: f64, altitude: f64, fov: f64) -> Self {
        let mut c = Self { azimuth: 0.0, altitude: 0.0, fov: 1.0 };
        c.set(azimuth.to_radians(), altitude.to_radians(), fov.to_radians());
        c
    }

    pub fn set(&mut self, azimuth: f64, altitude: f64, fov: f64) {
        self.azimuth = azimuth.rem_euclid(TAU);
        self.altitude = altitude.clamp(-FRAC_PI_2, FRAC_PI_2);
        self.fov = fov.clamp(CLOSEST_FOV_DEG.to_radians(), MAX_FOV_DEG.to_radians());
    }

    /// Rotation from ENU to view space.
    pub fn enu_to_view(&self) -> Mat3 {
        let f = enu_from_altaz(self.altitude, self.azimuth);
        let (sa, ca) = self.azimuth.sin_cos();
        let r = Vec3::new(ca, -sa, 0.0);
        let u = r.cross(f);
        Mat3::from_row_vectors(r, u, -f)
    }

    /// Stereographic scale: projection-plane units to NDC, vertically.
    pub fn proj_scale(&self) -> f64 {
        1.0 / (2.0 * (self.fov / 4.0).tan())
    }

    /// Turns the view so the sky follows a drag of (dx, dy) pixels.
    pub fn drag(&mut self, dx: f64, dy: f64, viewport_height: f64) {
        let rad_per_px = 2.0 / (self.proj_scale() * viewport_height);
        self.set(self.azimuth - dx * rad_per_px, self.altitude + dy * rad_per_px, self.fov);
    }

    pub fn zoom(&mut self, factor: f64) {
        self.set(self.azimuth, self.altitude, self.fov * factor);
    }

    /// Faintest magnitude drawn, deeper as the field narrows: 15 at the
    /// narrowest, as a telescope at high power shows, so the moons of
    /// Uranus and Neptune appear, and Pluto (about 14.4).
    pub fn magnitude_limit(&self) -> f64 {
        (6.3 + 2.4 * (60.0 / self.fov.to_degrees()).log10()).clamp(5.6, 15.0)
    }

    /// Faintest star that gets a name label: only the brighter ones in a
    /// wide view, more as the field narrows.
    pub fn star_label_limit(&self) -> f64 {
        self.magnitude_limit() - 3.4
    }
}

/// The shaders' projection, on the CPU, for picking and label placement.
/// It runs the same steps as the shaders: parallax, light bending,
/// aberration, refraction, then the stereographic projection.
pub struct Projector {
    frame: SkyFrame,
    enu_to_view: Mat3,
    k: f64,
    aspect: f64,
    width: f64,
    height: f64,
    years: f64,
}

impl Projector {
    /// `years` is the time since the catalogue epoch, for proper motion.
    pub fn new(camera: &Camera, frame: &SkyFrame, size: (u32, u32), years: f64) -> Self {
        let (width, height) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
        Self {
            frame: *frame,
            enu_to_view: camera.enu_to_view(),
            k: camera.proj_scale(),
            aspect: width / height,
            width,
            height,
            years,
        }
    }

    /// Years since the catalogue epoch, for proper motion.
    pub fn years(&self) -> f64 {
        self.years
    }

    /// Where an astrometric ICRS direction is seen in the local sky (ENU).
    pub fn observed(&self, astrometric: Vec3) -> Vec3 {
        self.frame.observed(astrometric)
    }

    /// Where a star is seen in the local sky (ENU) at this frame's date.
    pub fn star_observed(&self, star: &sky_catalog::Star) -> Vec3 {
        self.observed(star.astrometric(self.years, &self.frame.astrometry))
    }

    /// Pixel position of an astrometric ICRS direction, or None if it is
    /// behind the viewer.
    pub fn to_pixels(&self, astrometric: Vec3) -> Option<(f64, f64)> {
        self.enu_to_pixels(self.observed(astrometric))
    }

    /// Pixel position of a direction in the local sky (east-north-up).
    pub fn enu_to_pixels(&self, enu: Vec3) -> Option<(f64, f64)> {
        self.view_to_pixels(self.enu_to_view * enu)
    }

    fn view_to_pixels(&self, v: Vec3) -> Option<(f64, f64)> {
        let denom = 1.0 - v.z;
        if denom < 0.02 {
            return None;
        }
        let (sx, sy) = (2.0 * v.x / denom, 2.0 * v.y / denom);
        let (nx, ny) = (sx * self.k / self.aspect, sy * self.k);
        Some(((nx + 1.0) * 0.5 * self.width, (1.0 - ny) * 0.5 * self.height))
    }

    pub fn star_pixels(&self, star: &sky_catalog::Star) -> Option<(f64, f64)> {
        self.enu_to_pixels(self.star_observed(star))
    }

    /// How many pixels a small angle at `enu` spans on screen: the
    /// stereographic scale grows away from the centre as 1 / cos²(θ/2).
    pub fn angle_to_pixels(&self, enu: Vec3, angle: f64) -> f64 {
        let v = self.enu_to_view * enu;
        angle * self.k * self.height / (1.0 - v.z).max(0.02)
    }

    pub fn to_ndc(&self, px: (f64, f64)) -> (f64, f64) {
        (px.0 / self.width * 2.0 - 1.0, 1.0 - px.1 / self.height * 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_looks_where_it_says() {
        let cam = Camera::from_degrees(135.0, 20.0, 60.0);
        let ahead = enu_from_altaz(20f64.to_radians(), 135f64.to_radians());
        let v = cam.enu_to_view() * ahead;
        assert!((v - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-12);
        // The zenith is above the centre of the screen, not to the side.
        let up = cam.enu_to_view() * Vec3::new(0.0, 0.0, 1.0);
        assert!(up.x.abs() < 1e-12 && up.y > 0.0);
    }

    #[test]
    fn field_edges_land_on_screen_edges() {
        let cam = Camera::from_degrees(0.0, 0.0, 90.0);
        // A point 45° above the view centre (half the vertical FOV).
        let enu = enu_from_altaz(45f64.to_radians(), 0.0);
        let v = cam.enu_to_view() * enu;
        let s = 2.0 * v.y / (1.0 - v.z);
        assert!((s * cam.proj_scale() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn east_is_left_when_facing_south() {
        let cam = Camera::from_degrees(180.0, 10.0, 60.0);
        let east = cam.enu_to_view() * Vec3::new(1.0, 0.0, 0.0);
        assert!(east.x < -0.9, "east should be on the left, got {east:?}");
    }
}
