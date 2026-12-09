// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! Any bytes given to the star file parser must give a catalogue or an
//! error, never a panic or an oversized allocation.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(catalog) = sky_catalog::StarCatalog::parse(data) {
        // Whatever parses must be usable without panicking.
        for star in catalog.stars.iter().take(64) {
            let _ = star.direction_at(1000.0);
        }
    }
});
