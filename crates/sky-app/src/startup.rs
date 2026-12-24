// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether the last start got as far as drawing the sky, and safer
//! graphics for this one when it did not.
//!
//! A graphics driver can hang while it starts, and nothing in the program
//! can stop it. So a small file in the settings folder says which graphics
//! a start is using, and the first frame drawn removes it. If the file is
//! still there at the next start, that start did not finish (the driver
//! hung, or the window was closed before the sky came up), and this start
//! steps down: from the fastest graphics to the built-in ones, and from
//! those to drawing in software, which needs no graphics driver at all.

use sky_render::GpuChoice;
use std::path::{Path, PathBuf};

/// The file, in the settings folder.
pub const FILE: &str = "starting.txt";

/// The start in progress.
pub struct Startup {
    path: PathBuf,
    /// The graphics this start uses.
    pub choice: GpuChoice,
    /// The graphics the last start did not finish with, when this start
    /// steps down from them.
    pub stepped_down_from: Option<GpuChoice>,
    done: bool,
}

/// The next safer graphics after `failed`.
pub fn safer(failed: GpuChoice) -> GpuChoice {
    match failed {
        GpuChoice::Auto | GpuChoice::Discrete => GpuChoice::Integrated,
        GpuChoice::Integrated | GpuChoice::Software => GpuChoice::Software,
    }
}

impl Startup {
    /// Begins a start with `asked`, or with safer graphics if the last
    /// start did not finish. A choice given on the command line is kept
    /// as it is.
    pub fn begin(dir: &Path, asked: GpuChoice, from_command_line: bool) -> Self {
        let path = dir.join(FILE);
        let unfinished = std::fs::read_to_string(&path).ok().map(|text| GpuChoice::parse(text.trim()));
        let (choice, stepped_down_from) = match unfinished {
            Some(failed) if !from_command_line => {
                let failed = failed.unwrap_or(asked);
                (safer(failed), Some(failed))
            }
            _ => (asked, None),
        };
        let _ = std::fs::create_dir_all(dir);
        if let Err(e) = std::fs::write(&path, choice.name()) {
            eprintln!("startup: cannot write {}: {e}", path.display());
        }
        Self { path, choice, stepped_down_from, done: false }
    }

    /// The sky is on the screen: this start finished.
    pub fn finish(&mut self) {
        if !self.done {
            self.done = true;
            let _ = std::fs::remove_file(&self.path);
        }
    }

    /// Whether this start has finished.
    pub fn finished(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unfinished_start_steps_down_once_each_time() {
        let dir = std::env::temp_dir().join(format!("hipparchus-startup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let mut first = Startup::begin(&dir, GpuChoice::Auto, false);
        assert_eq!((first.choice, first.stepped_down_from), (GpuChoice::Auto, None));
        first.finish();
        assert!(!dir.join(FILE).exists(), "a finished start leaves nothing behind");

        // Started, but never drew: the next start uses the built-in graphics,
        // then software.
        let _hung = Startup::begin(&dir, GpuChoice::Auto, false);
        let second = Startup::begin(&dir, GpuChoice::Auto, false);
        assert_eq!((second.choice, second.stepped_down_from), (GpuChoice::Integrated, Some(GpuChoice::Auto)));
        let third = Startup::begin(&dir, GpuChoice::Auto, false);
        assert_eq!(third.choice, GpuChoice::Software);
        let fourth = Startup::begin(&dir, GpuChoice::Auto, false);
        assert_eq!(fourth.choice, GpuChoice::Software, "software is as safe as it gets");

        // The command line is obeyed as given.
        let asked = Startup::begin(&dir, GpuChoice::Discrete, true);
        assert_eq!((asked.choice, asked.stepped_down_from), (GpuChoice::Discrete, None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
