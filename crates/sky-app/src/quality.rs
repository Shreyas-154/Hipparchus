// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! How much detail the sky is drawn with, for the graphics in use, and the
//! frame-time readout that shows what that costs.

use sky_ui::settings::Quality;
use std::time::{Duration, Instant};

/// The render scale the quality setting asks for on graphics of this kind.
/// Automatic: full resolution on a graphics card, 80% on built-in
/// graphics, 60% when drawing in software. Built-in graphics need the
/// smaller sky to stay well above 60 frames a second at 1080p.
pub fn render_scale(quality: Quality, kind: wgpu::DeviceType) -> f32 {
    quality.render_scale().unwrap_or(match kind {
        wgpu::DeviceType::IntegratedGpu => 0.8,
        wgpu::DeviceType::Cpu => 0.6,
        _ => 1.0,
    })
}

/// "Medium, 80%", or "Automatic: High, 100%".
/// The kind of graphics, as the first-run setup weighs it for the star
/// pack it recommends.
pub fn graphics_of(kind: wgpu::DeviceType) -> sky_ui::setup::Graphics {
    use sky_ui::setup::Graphics;
    match kind {
        wgpu::DeviceType::DiscreteGpu => Graphics::Card,
        wgpu::DeviceType::IntegratedGpu => Graphics::BuiltIn,
        wgpu::DeviceType::Cpu => Graphics::Software,
        wgpu::DeviceType::VirtualGpu | wgpu::DeviceType::Other => Graphics::Unknown,
    }
}

pub fn describe(quality: Quality, kind: wgpu::DeviceType) -> String {
    let scale = render_scale(quality, kind);
    let level = match scale {
        s if s >= 1.0 => "High",
        s if s >= 0.8 => "Medium",
        _ => "Low",
    };
    let percent = (scale * 100.0).round();
    if quality == Quality::Auto { format!("Automatic: {level}, {percent}%") } else { format!("{level}, {percent}%") }
}

/// Times between frames and the work of each, smoothed, for the readout.
#[derive(Default)]
pub struct FrameTimes {
    last: Option<Instant>,
    interval: Option<f64>,
    work: Option<f64>,
}

/// How much of each new frame goes into the averages.
const SMOOTHING: f64 = 0.1;
/// A gap longer than this is the app idling, not a slow frame.
const IDLE: Duration = Duration::from_millis(250);

impl FrameTimes {
    /// Notes a frame that started at `started` and took `work` of the
    /// processor's time to prepare and send.
    pub fn record(&mut self, started: Instant, work: Duration) {
        let mix = |old: Option<f64>, new: f64| Some(old.map_or(new, |o| o + SMOOTHING * (new - o)));
        if let Some(last) = self.last {
            let gap = started - last;
            if gap < IDLE {
                self.interval = mix(self.interval, gap.as_secs_f64());
            }
        }
        self.last = Some(started);
        self.work = mix(self.work, work.as_secs_f64());
    }

    /// "74 frames a second, 3.2 ms each to prepare", while frames are
    /// being drawn one after another.
    pub fn line(&self) -> String {
        let work = self.work.map_or(String::new(), |w| format!("{:.1} ms each to prepare", w * 1000.0));
        match self.interval {
            Some(i) if i > 0.0 => format!("{:.0} frames a second, {work}", 1.0 / i),
            _ => format!("Idle (drawn only when something changes), {work}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_quality_follows_the_graphics() {
        assert_eq!(render_scale(Quality::Auto, wgpu::DeviceType::DiscreteGpu), 1.0);
        assert_eq!(render_scale(Quality::Auto, wgpu::DeviceType::IntegratedGpu), 0.8);
        assert_eq!(render_scale(Quality::Auto, wgpu::DeviceType::Cpu), 0.6);
        assert_eq!(render_scale(Quality::Low, wgpu::DeviceType::DiscreteGpu), 0.6);
        assert_eq!(describe(Quality::Auto, wgpu::DeviceType::IntegratedGpu), "Automatic: Medium, 80%");
        assert_eq!(describe(Quality::High, wgpu::DeviceType::Cpu), "High, 100%");
    }

    #[test]
    fn frame_times_ignore_idle_gaps() {
        let mut t = FrameTimes::default();
        let start = Instant::now();
        assert!(t.line().starts_with("Idle"));
        for i in 0..20 {
            t.record(start + Duration::from_millis(i * 16), Duration::from_millis(2));
        }
        assert!(t.line().starts_with("62 frames a second, 2.0 ms"), "{}", t.line());
        // A pause of a second is not counted as a slow frame.
        t.record(start + Duration::from_millis(20 * 16 + 1000), Duration::from_millis(2));
        assert!(t.line().starts_with("62 frames a second"), "{}", t.line());
    }
}
