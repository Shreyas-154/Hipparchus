// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Hipparchus interface, as set out in DESIGN.md: the settings and the
//! user's profile, the files they live in, how numbers are written, the
//! Alidade theme, its widgets, and the panels drawn with egui.
//!
//! It never depends on sky-render. The app composes the two: it draws the
//! sky, then egui's output over it with its own painter.

pub mod about;
pub mod chrome;
pub mod credits;
pub mod fonts;
pub mod format;
pub mod keys;
pub mod panel;
pub mod search;
pub mod settings;
pub mod setup;
pub mod store;
pub mod theme;
pub mod timebar;
pub mod timeline;
pub mod tonight;
pub mod widgets;

/// The egui this crate is built on, for the app's painter and input.
pub use egui;
