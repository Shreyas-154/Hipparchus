// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small double-precision vector and rotation types.
//!
//! Rotation helpers follow the SOFA convention: `rot_z(a)` rotates the
//! coordinate *frame* by `a` about z, which turns a fixed vector by `-a`.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Unit vector from spherical angles in radians (longitude, latitude),
    /// e.g. right ascension and declination.
    pub fn from_spherical(lon: f64, lat: f64) -> Self {
        let (sl, cl) = lon.sin_cos();
        let (sb, cb) = lat.sin_cos();
        Self::new(cb * cl, cb * sl, sb)
    }

    /// Longitude in [0, 2π) and latitude in [-π/2, π/2], in radians.
    pub fn to_spherical(self) -> (f64, f64) {
        let lon = self.y.atan2(self.x).rem_euclid(std::f64::consts::TAU);
        let lat = (self.z / self.length()).clamp(-1.0, 1.0).asin();
        (lon, lat)
    }

    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalize(self) -> Self {
        self * (1.0 / self.length())
    }

    /// Angle between two vectors in radians, accurate for small angles too.
    pub fn angle_to(self, o: Self) -> f64 {
        self.cross(o).length().atan2(self.dot(o))
    }

    pub fn to_f32(self) -> [f32; 3] {
        [self.x as f32, self.y as f32, self.z as f32]
    }

    pub fn from_f32(v: [f32; 3]) -> Self {
        Self::new(v[0] as f64, v[1] as f64, v[2] as f64)
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

/// Row-major 3×3 matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub rows: [[f64; 3]; 3],
}

impl Mat3 {
    pub const IDENTITY: Self = Self { rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] };

    pub const fn from_rows(r0: [f64; 3], r1: [f64; 3], r2: [f64; 3]) -> Self {
        Self { rows: [r0, r1, r2] }
    }

    pub fn from_row_vectors(r0: Vec3, r1: Vec3, r2: Vec3) -> Self {
        Self::from_rows([r0.x, r0.y, r0.z], [r1.x, r1.y, r1.z], [r2.x, r2.y, r2.z])
    }

    pub fn row(&self, i: usize) -> Vec3 {
        let r = self.rows[i];
        Vec3::new(r[0], r[1], r[2])
    }

    pub fn transpose(&self) -> Self {
        let r = &self.rows;
        Self::from_rows([r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]])
    }

    /// Frame rotation about x (SOFA `iauRx`).
    pub fn rot_x(a: f64) -> Self {
        let (s, c) = a.sin_cos();
        Self::from_rows([1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c])
    }

    /// Frame rotation about y (SOFA `iauRy`).
    pub fn rot_y(a: f64) -> Self {
        let (s, c) = a.sin_cos();
        Self::from_rows([c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c])
    }

    /// Frame rotation about z (SOFA `iauRz`).
    pub fn rot_z(a: f64) -> Self {
        let (s, c) = a.sin_cos();
        Self::from_rows([c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0])
    }

    /// Column-major 4×4 with the rotation in the upper-left block, the
    /// layout a WGSL `mat4x4<f32>` uniform expects.
    pub fn to_gpu_mat4(&self) -> [[f32; 4]; 4] {
        let r = &self.rows;
        let mut m = [[0.0f32; 4]; 4];
        for (col, out) in m.iter_mut().enumerate().take(3) {
            for (row, cell) in out.iter_mut().enumerate().take(3) {
                *cell = r[row][col] as f32;
            }
        }
        m[3][3] = 1.0;
        m
    }
}

impl Mul for Mat3 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| self.rows[i][k] * o.rows[k][j]).sum();
            }
        }
        Self { rows: out }
    }
}

impl Mul<Vec3> for Mat3 {
    type Output = Vec3;
    fn mul(self, v: Vec3) -> Vec3 {
        Vec3::new(self.row(0).dot(v), self.row(1).dot(v), self.row(2).dot(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn frame_rotation_turns_vectors_backwards() {
        // Rotating the frame +90° about z puts the old +y axis on the new +x.
        let v = Mat3::rot_z(FRAC_PI_2) * Vec3::new(0.0, 1.0, 0.0);
        assert!((v - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-15);
    }

    #[test]
    fn spherical_round_trip() {
        let v = Vec3::from_spherical(5.5, -0.7);
        let (lon, lat) = v.to_spherical();
        assert!((lon - 5.5).abs() < 1e-14 && (lat + 0.7).abs() < 1e-14);
    }

    #[test]
    fn gpu_layout_is_column_major() {
        let m = Mat3::from_rows([1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]);
        let g = m.to_gpu_mat4();
        assert_eq!(g[0][..3], [1.0, 4.0, 7.0]);
        assert_eq!(g[2][..3], [3.0, 6.0, 9.0]);
    }
}
