// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! The star-name and constellation-figure parsers must accept any text
//! without panicking.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = sky_catalog::parse_names(text);
    let _ = sky_catalog::parse_figures(text);
});
