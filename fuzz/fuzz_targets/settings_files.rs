// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings files are untrusted input. Reading any text must not
//! panic, and writing settings into any text, then reading it back, must
//! give exactly those settings: the user's layout is kept, never their
//! mistakes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sky_ui::settings::{FileKind, Settings};
use sky_ui::store;

fuzz_target!(|text: &str| {
    for kind in FileKind::ALL {
        let mut read = Settings::default();
        let _ = store::read(kind, text, &mut read);

        let mut wanted = Settings::default();
        wanted.profile.you.name = "Observer \"one\"".into();
        wanted.profile.home.latitude = -33.8568;
        wanted.display.ground = false;
        wanted.display.star_saturation = 0.35;
        let written = store::write(kind, Some(text), &wanted);
        let mut back = Settings::default();
        let report = store::read(kind, &written, &mut back);
        assert!(!report.unreadable, "wrote a file that cannot be read:\n{written}");
        let same = match kind {
            FileKind::Profile => back.profile == wanted.profile,
            FileKind::Config => {
                back.display == wanted.display && back.view == wanted.view && back.interface == wanted.interface
            }
        };
        assert!(same, "wrote one thing, read another:\n{written}");
    }
});
