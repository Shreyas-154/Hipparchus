// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turning the view to something (DESIGN.md section 5). Camera moves are
//! never instant: the direction swings along the great circle and the
//! field of view changes in log space, settling like a critically damped
//! spring in `0.4 + 0.25 · log2(1 + angle / 10°)` seconds, 0.4 to 2. A
//! long move at a narrow field opens the view on the way and closes it at
//! the end, so the sky never smears past.

use sky_catalog::Found;
use sky_core::Vec3;
use sky_core::frames::altaz_from_enu;
use sky_render::Camera;
use std::f64::consts::PI;
use std::time::Instant;

const SHORTEST: f64 = 0.4;
const LONGEST: f64 = 2.0;
/// The spring's stiffness over a whole move: released from rest, it has
/// come all but (1 + k)·e^−k ≈ 0.5% of the way at the end.
const SETTLE: f64 = 7.4;
/// The widest the view opens on the way, radians (60°).
const WIDEST_ON_THE_WAY: f64 = PI / 3.0;

/// How long a move through `angle` radians takes, seconds.
pub fn duration(angle: f64) -> f64 {
    (0.4 + 0.25 * (1.0 + angle.to_degrees() / 10.0).log2()).clamp(SHORTEST, LONGEST)
}

/// How far along a move is at `t`, the fraction of its time gone: a
/// critically damped spring released from rest, scaled to arrive at 1.
pub fn ease(t: f64) -> f64 {
    let spring = |u: f64| 1.0 - (1.0 + u) * (-u).exp();
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        spring(SETTLE * t) / spring(SETTLE)
    }
}

/// The direction a fraction `e` of the way from `a` to `b` along the
/// great circle between them. Opposite directions have no one great
/// circle: the way then goes over the side of `a` nearer the zenith.
pub fn slerp(a: Vec3, b: Vec3, e: f64) -> Vec3 {
    let angle = a.angle_to(b);
    if angle < 1e-12 {
        return b;
    }
    if angle > PI - 1e-6 {
        let up = Vec3::new(0.0, 0.0, 1.0);
        let side = up - a * a.dot(up);
        let side = if side.length() < 1e-9 { Vec3::new(0.0, 1.0, 0.0) } else { side.normalize() };
        return if e < 0.5 { slerp(a, side, 2.0 * e) } else { slerp(side, b, 2.0 * e - 1.0) };
    }
    let s = angle.sin();
    (a * (((1.0 - e) * angle).sin() / s) + b * ((e * angle).sin() / s)).normalize()
}

/// The field of view a fraction `e` of the way through a move of `angle`
/// radians from a field of `from` to one of `to`: in log space, opened
/// on the way when the move is long beside the field.
pub fn fov_along(from: f64, to: f64, angle: f64, e: f64) -> f64 {
    let (lf, lt) = (from.ln(), to.ln());
    let base = lf + (lt - lf) * e;
    let peak = (0.75 * angle).clamp(f64::MIN_POSITIVE, WIDEST_ON_THE_WAY).ln();
    let opened = (peak - lf.max(lt)).max(0.0);
    (base + 4.0 * e * (1.0 - e) * opened).exp()
}

/// The camera looking along `dir` (east-north-up). Looking straight up or
/// down, where the azimuth means nothing, it keeps `azimuth`.
pub fn pointed(dir: Vec3, fov: f64, azimuth: f64) -> Camera {
    let (alt, az) = altaz_from_enu(dir);
    let az = if dir.x.hypot(dir.y) < 1e-9 { azimuth } else { az };
    let mut camera = Camera { azimuth: 0.0, altitude: 0.0, fov: 1.0 };
    camera.set(az, alt, fov);
    camera
}

/// A move of the view under way.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    /// What the view is turning to; its place is asked for each frame, so
    /// the move ends on it even as the sky turns.
    pub target: Found,
    from: Vec3,
    from_fov: f64,
    to_fov: f64,
    angle: f64,
    start: Instant,
    seconds: f64,
}

impl Glide {
    /// A move from where `camera` looks to `to`, arriving with a field of
    /// `to_fov`.
    pub fn new(camera: &Camera, target: Found, to: Vec3, to_fov: f64, now: Instant) -> Self {
        let from = sky_core::frames::enu_from_altaz(camera.altitude, camera.azimuth);
        let angle = from.angle_to(to);
        // A change of field alone takes time too: a doubling counts as 10°.
        let zoom = (to_fov / camera.fov).log2().abs() * 10f64.to_radians();
        Self { target, from, from_fov: camera.fov, to_fov, angle, start: now, seconds: duration(angle.max(zoom)) }
    }

    /// The camera at `now`, with the target now seen at `to`, and whether
    /// the move is over.
    pub fn camera_at(&self, camera: &Camera, to: Vec3, now: Instant) -> (Camera, bool) {
        let t = now.saturating_duration_since(self.start).as_secs_f64() / self.seconds;
        let e = ease(t);
        let fov = fov_along(self.from_fov, self.to_fov, self.angle, e);
        (pointed(slerp(self.from, to, e), fov, camera.azimuth), t >= 1.0)
    }

    /// Zooming during a move zooms where it is going as well.
    pub fn zoom(&mut self, factor: f64) {
        self.from_fov *= factor;
        self.to_fov *= factor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sky_core::frames::enu_from_altaz;
    use std::time::Duration;

    #[test]
    fn moves_take_longer_the_further_they_go() {
        assert_eq!(duration(0.0), 0.4);
        assert!((duration(10f64.to_radians()) - 0.65).abs() < 1e-12);
        assert!((duration(90f64.to_radians()) - (0.4 + 0.25 * 10f64.log2())).abs() < 1e-12);
        assert!((duration(PI) - (0.4 + 0.25 * 19f64.log2())).abs() < 1e-9, "half the sky: under 1.5 s");
        assert_eq!(duration(1e6), LONGEST);
    }

    #[test]
    fn the_spring_starts_from_rest_and_arrives() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert_eq!(ease(2.0), 1.0);
        let steps: Vec<f64> = (0..=100).map(|i| ease(f64::from(i) / 100.0)).collect();
        assert!(steps.windows(2).all(|w| w[1] >= w[0]), "never goes back");
        assert!(steps[1] < 0.005, "starts gently: {}", steps[1]);
        assert!(steps[50] > 0.85, "most of the way by half time: {}", steps[50]);
        assert!(1.0 - steps[99] < 0.001, "arrives without a jump: {}", steps[99]);
    }

    #[test]
    fn the_way_is_the_great_circle() {
        let a = enu_from_altaz(0.0, 0.0);
        let b = enu_from_altaz(0.0, PI / 2.0);
        let mid = slerp(a, b, 0.5);
        let (alt, az) = altaz_from_enu(mid);
        assert!(alt.abs() < 1e-12 && (az - PI / 4.0).abs() < 1e-12);
        assert!((slerp(a, b, 0.0) - a).length() < 1e-12 && (slerp(a, b, 1.0) - b).length() < 1e-12);
        // Opposite directions go over the top.
        let back = enu_from_altaz(0.0, PI);
        let over = slerp(a, back, 0.5);
        assert!((over.z - 1.0).abs() < 1e-9, "{over:?}");
        assert!((slerp(a, back, 0.25).length() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn long_moves_open_the_view_on_the_way() {
        let deg = |x: f64| x.to_radians();
        let narrow = deg(2.0);
        // Across the sky at 2°: open to 60° in the middle, 2° at both ends.
        assert!((fov_along(narrow, narrow, deg(120.0), 0.0) - narrow).abs() < 1e-12);
        assert!((fov_along(narrow, narrow, deg(120.0), 0.5) - deg(60.0)).abs() < 1e-9);
        assert!((fov_along(narrow, narrow, deg(120.0), 1.0) - narrow).abs() < 1e-12);
        // A short move inside the field does not open it.
        assert!((fov_along(deg(60.0), deg(60.0), deg(20.0), 0.5) - deg(60.0)).abs() < 1e-9);
        // A zoom alone is geometric.
        assert!((fov_along(deg(10.0), deg(40.0), 0.0, 0.5) - deg(20.0)).abs() < 1e-9);
    }

    #[test]
    fn a_glide_ends_on_the_target() {
        let camera = Camera::from_degrees(0.0, 20.0, 30.0);
        let to = enu_from_altaz(40f64.to_radians(), 100f64.to_radians());
        let now = Instant::now();
        let glide = Glide::new(&camera, Found::Star(0), to, camera.fov, now);
        let (start, done) = glide.camera_at(&camera, to, now);
        assert!(!done && (start.altitude - camera.altitude).abs() < 1e-9 && start.azimuth.abs() < 1e-9);
        let (end, done) = glide.camera_at(&camera, to, now + Duration::from_secs(3));
        assert!(done);
        assert!((end.altitude.to_degrees() - 40.0).abs() < 1e-9 && (end.azimuth.to_degrees() - 100.0).abs() < 1e-9);
        assert!((end.fov - camera.fov).abs() < 1e-12);
        // Straight up, the azimuth is kept.
        let up = pointed(Vec3::new(0.0, 0.0, 1.0), 1.0, 1.25);
        assert_eq!(up.azimuth, 1.25);
    }
}
