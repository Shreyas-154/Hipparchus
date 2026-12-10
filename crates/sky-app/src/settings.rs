// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where files live, and the user's settings file.

use serde::Deserialize;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "Hipparchus";
const CONFIG_FILE: &str = "config.toml";

/// Folder holding stars.bin and friends.
///
/// `HIPPARCHUS_DATA_DIR`, else `skydata` beside the executable, else the
/// platform's local data folder.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("HIPPARCHUS_DATA_DIR") {
        return dir.into();
    }
    if let Some(beside) =
        std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.join("skydata"))).filter(|p| p.is_dir())
    {
        return beside;
    }
    platform_dir("LOCALAPPDATA", ".local/share").join("skydata")
}

/// `HIPPARCHUS_CONFIG_DIR`, else the platform's settings folder.
pub fn config_dir() -> PathBuf {
    match std::env::var_os("HIPPARCHUS_CONFIG_DIR") {
        Some(dir) => dir.into(),
        None => platform_dir("APPDATA", ".config"),
    }
}

fn platform_dir(windows_var: &str, unix_home_subdir: &str) -> PathBuf {
    if cfg!(windows) {
        if let Some(base) = std::env::var_os(windows_var) {
            return PathBuf::from(base).join(APP_DIR);
        }
    } else if cfg!(target_os = "macos") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support").join(APP_DIR);
        }
    } else {
        let xdg = if unix_home_subdir == ".config" { "XDG_CONFIG_HOME" } else { "XDG_DATA_HOME" };
        if let Some(base) = std::env::var_os(xdg) {
            return PathBuf::from(base).join("hipparchus");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(unix_home_subdir).join("hipparchus");
        }
    }
    PathBuf::from(APP_DIR)
}

// Default is derived, not parsed from DEFAULT_CONFIG: serde calls Default
// while deserialising, which would recurse. A test checks the two agree.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub observer: ObserverSettings,
    pub view: ViewSettings,
    pub display: DisplaySettings,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ObserverSettings {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub elevation: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ViewSettings {
    pub azimuth: f64,
    pub altitude: f64,
    pub fov: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplaySettings {
    pub ground: bool,
    pub constellations: bool,
    pub boundaries: bool,
    pub altaz_grid: bool,
    pub equatorial_grid: bool,
    pub star_brightness: f32,
    pub star_saturation: f32,
    pub refraction: bool,
    pub atmosphere: bool,
}

// The serde defaults mirror DEFAULT_CONFIG so a partial file still works.
impl Default for ObserverSettings {
    fn default() -> Self {
        Self { name: "Royal Observatory, Greenwich".into(), latitude: 51.4769, longitude: -0.0005, elevation: 46.0 }
    }
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self { azimuth: 180.0, altitude: 25.0, fov: 100.0 }
    }
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            ground: true,
            constellations: true,
            boundaries: false,
            altaz_grid: false,
            equatorial_grid: false,
            star_brightness: 1.0,
            star_saturation: 0.6,
            refraction: true,
            atmosphere: true,
        }
    }
}

/// Written on first run so there is a file to edit.
pub const DEFAULT_CONFIG: &str = r#"# Hipparchus settings. Delete this file to get the defaults back.

[observer]
name = "Royal Observatory, Greenwich"
# Degrees. North and east are positive.
latitude = 51.4769
longitude = -0.0005
# Metres above sea level. Sets the air pressure used for refraction.
elevation = 46.0

[view]
# Where the view starts. Azimuth is measured from north through east.
azimuth = 180.0
altitude = 25.0
# Vertical field of view in degrees (1 to 200).
fov = 100.0

[display]
ground = true
# Constellation figures, and the IAU boundaries between constellations.
constellations = true
boundaries = false
altaz_grid = false
equatorial_grid = false
# Multiplies star brightness.
star_brightness = 1.0
# 0 draws every star white, 1 gives full black-body colour.
star_saturation = 0.6
# Bend starlight through the air as it really is (lifts stars near the
# horizon by up to half a degree). Off shows the airless, geometric sky.
refraction = true
# Draw the lit sky of day and twilight, which hides the stars as the real
# sky does. Off shows the stars at any hour.
atmosphere = true
"#;

/// Puts the settings file back to its defaults, keeping the old one as
/// `config.toml.bak`. Returns the settings file's path.
pub fn reset(dir: &Path) -> anyhow::Result<PathBuf> {
    use anyhow::Context;
    let path = dir.join(CONFIG_FILE);
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    if path.exists() {
        let backup = dir.join(format!("{CONFIG_FILE}.bak"));
        std::fs::rename(&path, &backup).with_context(|| format!("keeping a copy as {}", backup.display()))?;
    }
    std::fs::write(&path, DEFAULT_CONFIG).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

pub struct LoadedSettings {
    pub settings: Settings,
    pub path: PathBuf,
    /// Set when the file existed but could not be used.
    pub problem: Option<String>,
}

/// Reads the settings file, creating it with defaults if it is missing.
/// A file that cannot be read or parsed falls back to defaults and is left
/// untouched, so a typo never loses the user's edits.
pub fn load(dir: &Path) -> LoadedSettings {
    let path = dir.join(CONFIG_FILE);
    let (settings, problem) = match std::fs::read_to_string(&path) {
        Ok(text) => match toml::from_str::<Settings>(&text) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(format!("{}: {e}", path.display()))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let written = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&path, DEFAULT_CONFIG));
            let problem = written.err().map(|e| format!("could not create {}: {e}", path.display()));
            (Settings::default(), problem)
        }
        Err(e) => (Settings::default(), Some(format!("{}: {e}", path.display()))),
    };
    LoadedSettings { settings, path, problem }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_matches_default_structs() {
        let file: Settings = toml::from_str(DEFAULT_CONFIG).unwrap();
        let code = Settings::default();
        assert_eq!(format!("{file:?}"), format!("{code:?}"));
    }

    #[test]
    fn partial_files_fill_in_defaults() {
        let s: Settings = toml::from_str("[observer]\nlatitude = -33.9\n").unwrap();
        assert_eq!(s.observer.latitude, -33.9);
        assert_eq!(s.observer.longitude, -0.0005);
        assert!(s.display.ground);
    }

    #[test]
    fn typos_are_reported() {
        assert!(toml::from_str::<Settings>("[observer]\nlatitud = 1.0\n").is_err());
    }
}
