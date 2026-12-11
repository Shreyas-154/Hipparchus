// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where files live. The settings themselves are declared, read and
//! written by `sky_ui::settings` and `sky_ui::store`.

use std::path::PathBuf;

const APP_DIR: &str = "Hipparchus";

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
