// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Background music: a quiet loop made for Hipparchus.
//!
//! It plays from start-up at the Volume setting, fading in over a few
//! seconds. The Music setting (and the M key) pauses and resumes it, and it
//! pauses while the window is minimised. The sound device is opened only
//! when music is wanted; without one, or if it fails, the app carries on
//! silently. Windows only for now: elsewhere the sound library needs the
//! system's audio headers to build, so the switch there does nothing yet.

/// Loudness grows roughly with the square of the amplitude, so the Volume
/// setting (0 to 1) is squared to give an even feel along its scale.
// Unused where there is no sound yet.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn amplitude(volume: f32) -> f32 {
    volume.clamp(0.0, 1.0).powi(2)
}

#[cfg(windows)]
mod imp {
    use super::amplitude;
    use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};
    use std::time::Duration;

    /// The track, built into the program so it can never go missing.
    pub(super) const TRACK: &[u8] = include_bytes!("../../../assets/audio/hipparchus-ambient-loop.ogg");
    const FADE_IN: Duration = Duration::from_secs(4);

    pub struct Music {
        /// Kept alive while playing: dropping it stops the sound.
        device: Option<MixerDeviceSink>,
        player: Option<Player>,
        /// The device could not be opened; not tried again this run.
        failed: bool,
        level: f32,
    }

    impl Music {
        pub fn new() -> Self {
            Self { device: None, player: None, failed: false, level: -1.0 }
        }

        /// Keeps playback in step with the settings and the window: `on`
        /// is the Music setting, `volume` the Volume setting (0 to 1),
        /// `hidden` true while the window is minimised.
        pub fn update(&mut self, on: bool, volume: f32, hidden: bool) {
            let wanted = on && !hidden && volume > 0.0;
            if wanted && self.player.is_none() && !self.failed {
                match start() {
                    Ok((device, player)) => {
                        self.device = Some(device);
                        self.player = Some(player);
                        self.level = -1.0;
                    }
                    Err(e) => {
                        eprintln!("music: {e}; carrying on without it");
                        self.failed = true;
                    }
                }
            }
            let Some(player) = &self.player else { return };
            let level = amplitude(volume);
            if (level - self.level).abs() > 1e-4 {
                player.set_volume(level);
                self.level = level;
            }
            if wanted && player.is_paused() {
                player.play();
            } else if !wanted && !player.is_paused() {
                player.pause();
            }
        }
    }

    fn start() -> Result<(MixerDeviceSink, Player), String> {
        let mut device = DeviceSinkBuilder::open_default_sink().map_err(|e| format!("no sound device ({e})"))?;
        device.log_on_drop(false);
        let track = rodio::Decoder::new_looped(std::io::Cursor::new(TRACK))
            .map_err(|e| format!("the music could not be read ({e})"))?;
        let player = Player::connect_new(device.mixer());
        player.set_volume(0.0);
        player.append(track.fade_in(FADE_IN));
        Ok((device, player))
    }
}

#[cfg(not(windows))]
mod imp {
    /// No sound outside Windows yet.
    pub struct Music;

    impl Music {
        pub fn new() -> Self {
            Self
        }

        pub fn update(&mut self, _on: bool, _volume: f32, _hidden: bool) {}
    }
}

pub use imp::Music;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_feels_even() {
        assert_eq!(amplitude(0.0), 0.0);
        assert_eq!(amplitude(1.0), 1.0);
        assert!((amplitude(0.5) - 0.25).abs() < 1e-6);
        assert_eq!(amplitude(2.0), 1.0, "clamped");
        assert_eq!(amplitude(-1.0), 0.0, "clamped");
    }

    #[cfg(windows)]
    #[test]
    fn the_track_decodes_and_loops() {
        use rodio::Source;
        let decoder = rodio::Decoder::new(std::io::Cursor::new(imp::TRACK)).expect("the track decodes");
        assert_eq!(u16::from(decoder.channels()), 2);
        assert_eq!(u32::from(decoder.sample_rate()), 48_000);
        let looped = rodio::Decoder::new_looped(std::io::Cursor::new(imp::TRACK)).expect("loops");
        // More than one pass of the 64-second track: it starts again.
        let samples = looped.take(2 * 48_000 * 70).count();
        assert_eq!(samples, 2 * 48_000 * 70);
    }
}
