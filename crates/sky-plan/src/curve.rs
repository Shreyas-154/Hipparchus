// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! A target's altitude through the night, sampled at even steps, and what
//! can be read from it: when it crosses a level, when it is highest, and
//! when it stands above a level.

/// Altitudes (radians) at `start`, `start + step`, ... (Julian dates).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    pub start: f64,
    pub step: f64,
    pub alt: Vec<f64>,
}

impl Curve {
    pub fn new(start: f64, step: f64, alt: Vec<f64>) -> Self {
        Self { start, step, alt }
    }

    /// The time of the last sample.
    pub fn end(&self) -> f64 {
        self.time(self.alt.len().saturating_sub(1))
    }

    fn time(&self, i: usize) -> f64 {
        self.start + self.step * i as f64
    }

    /// The altitude at `jd`, by a parabola through the three samples
    /// nearest it; held at the first or last sample outside the curve.
    pub fn at(&self, jd: f64) -> f64 {
        let n = self.alt.len();
        match n {
            0 => return f64::NAN,
            1 => return self.alt[0],
            2 => {
                let u = ((jd - self.start) / self.step).clamp(0.0, 1.0);
                return self.alt[0] + u * (self.alt[1] - self.alt[0]);
            }
            _ => {}
        }
        let x = ((jd - self.start) / self.step).clamp(0.0, (n - 1) as f64);
        let i = (x.round() as usize).clamp(1, n - 2);
        let u = x - i as f64;
        let (a, b, c) = (self.alt[i - 1], self.alt[i], self.alt[i + 1]);
        b + u * (c - a) / 2.0 + u * u * (a - 2.0 * b + c) / 2.0
    }

    /// Every time the altitude passes `level`, with true where it rises
    /// through it.
    pub fn crossings(&self, level: f64) -> Vec<(f64, bool)> {
        let mut out = Vec::new();
        for i in 0..self.alt.len().saturating_sub(1) {
            let (a, b) = (self.alt[i] - level, self.alt[i + 1] - level);
            if (a < 0.0) == (b < 0.0) {
                continue;
            }
            // Bisection on the interpolated curve: 30 halvings of a few
            // minutes is far below a second.
            let (mut lo, mut hi) = (self.time(i), self.time(i + 1));
            let rising = b > a;
            for _ in 0..30 {
                let mid = 0.5 * (lo + hi);
                if (self.at(mid) - level < 0.0) == rising {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push((0.5 * (lo + hi), rising));
        }
        out
    }

    /// When the altitude is highest between `from` and `to`, and how high.
    pub fn highest(&self, from: f64, to: f64) -> (f64, f64) {
        self.extreme(from, to, 1.0)
    }

    /// When the altitude is lowest between `from` and `to`, and how low.
    pub fn lowest(&self, from: f64, to: f64) -> (f64, f64) {
        self.extreme(from, to, -1.0)
    }

    fn extreme(&self, from: f64, to: f64, sign: f64) -> (f64, f64) {
        let mut best = (from, self.at(from));
        let mut consider = |t: f64| {
            if (from..=to).contains(&t) {
                let a = self.at(t);
                if sign * a > sign * best.1 {
                    best = (t, a);
                }
            }
        };
        consider(to);
        for i in 1..self.alt.len().saturating_sub(1) {
            let (a, b, c) = (self.alt[i - 1], self.alt[i], self.alt[i + 1]);
            consider(self.time(i));
            // The vertex of the parabola through the three samples.
            let curvature = a - 2.0 * b + c;
            if sign * curvature < 0.0 {
                let u = (a - c) / (2.0 * curvature);
                if u.abs() <= 1.0 {
                    consider(self.time(i) + u * self.step);
                }
            }
        }
        best
    }

    /// The spans between `from` and `to` in which the altitude is at
    /// least `level`.
    pub fn above(&self, level: f64, from: f64, to: f64) -> Vec<(f64, f64)> {
        let mut spans = Vec::new();
        let mut open = (self.at(from) >= level).then_some(from);
        for (t, rising) in self.crossings(level) {
            if t <= from || t >= to {
                continue;
            }
            match (rising, open) {
                (true, None) => open = Some(t),
                (false, Some(start)) => {
                    spans.push((start, t));
                    open = None;
                }
                _ => {}
            }
        }
        if let Some(start) = open {
            spans.push((start, to));
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// A sine of one cycle a day, sampled every ten minutes.
    fn sine(amplitude: f64, offset: f64) -> (Curve, impl Fn(f64) -> f64) {
        let f = move |t: f64| offset + amplitude * (TAU * t).sin();
        let step = 10.0 / 1440.0;
        (Curve::new(0.0, step, (0..=288).map(|i| f(i as f64 * step)).collect()), f)
    }

    #[test]
    fn crossings_and_extremes_are_found_within_a_second() {
        let (curve, f) = sine(1.0, 0.2);
        // sin(2πt) = −0.2: rising at t = 1 − asin(0.2)/2π and setting at
        // 0.5 + asin(0.2)/2π, each day.
        let a = 0.2f64.asin() / TAU;
        let found = curve.crossings(0.0);
        let expected = [(0.5 + a, false), (1.0 - a, true), (1.5 + a, false), (2.0 - a, true)];
        assert_eq!(found.len(), expected.len(), "{found:?}");
        for ((t, rising), (e, r)) in found.iter().zip(expected) {
            assert!((t - e).abs() * 86_400.0 < 1.0, "{t} against {e}");
            assert_eq!(*rising, r);
            assert!(f(*t).abs() < 1e-5);
        }
        let (t, alt) = curve.highest(0.0, 1.0);
        assert!((t - 0.25).abs() * 86_400.0 < 5.0 && (alt - 1.2).abs() < 1e-7, "{t} {alt}");
        let (t, alt) = curve.lowest(0.0, 1.0);
        assert!((t - 0.75).abs() * 86_400.0 < 5.0 && (alt + 0.8).abs() < 1e-7, "{t} {alt}");
        // Held at an end when the extreme lies outside the span.
        assert_eq!(curve.highest(0.3, 0.4).0, 0.3);
    }

    #[test]
    fn spans_above_a_level() {
        let (curve, _) = sine(1.0, 0.0);
        let spans = curve.above(0.5, 0.0, 2.0);
        assert_eq!(spans.len(), 2, "{spans:?}");
        // sin(2πt) ≥ 0.5 from t = 1/12 to 5/12.
        assert!((spans[0].0 - 1.0 / 12.0).abs() < 1e-5 && (spans[0].1 - 5.0 / 12.0).abs() < 1e-5);
        // Open at the start of the span when already above.
        assert_eq!(curve.above(0.5, 0.2, 0.3), vec![(0.2, 0.3)]);
        assert!(curve.above(1.5, 0.0, 2.0).is_empty());
    }
}
