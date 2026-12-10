// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fonts the interface ships with, all under the SIL Open Font
//! License (assets/fonts/, made by tools/pipeline/fonts.py).

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// Marcellus SC: the `display` role (nameplates, titles).
pub const MARCELLUS_SC: &[u8] = include_bytes!("../../../assets/fonts/MarcellusSC-Regular.ttf");
/// Archivo at 80% width with tabular figures: the `ui` and `data` roles,
/// and the names drawn on the sky.
pub const ARCHIVO_80: &[u8] = include_bytes!("../../../assets/fonts/Archivo80-Regular.ttf");
/// Archivo at full width: the `body` role.
pub const ARCHIVO: &[u8] = include_bytes!("../../../assets/fonts/Archivo-Regular.ttf");
/// Greek letters and superscript digits for designations (α Ori, π⁴ Ori),
/// which Archivo lacks.
pub const GREEK: &[u8] = include_bytes!("../../../assets/fonts/NotoSansGreek80-Regular.ttf");

pub const DISPLAY_FAMILY: &str = "display";
pub const UI_FAMILY: &str = "ui";

/// egui's font table: each role's font first, then fallbacks for the
/// characters it lacks.
pub fn definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::empty();
    for (name, bytes) in
        [("marcellus", MARCELLUS_SC), ("archivo80", ARCHIVO_80), ("archivo", ARCHIVO), ("greek", GREEK)]
    {
        defs.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let list = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
    defs.families.insert(FontFamily::Name(DISPLAY_FAMILY.into()), list(&["marcellus", "archivo80", "greek"]));
    defs.families.insert(FontFamily::Name(UI_FAMILY.into()), list(&["archivo80", "greek"]));
    defs.families.insert(FontFamily::Proportional, list(&["archivo", "greek"]));
    defs.families.insert(FontFamily::Monospace, list(&["archivo80", "greek"]));
    defs
}
