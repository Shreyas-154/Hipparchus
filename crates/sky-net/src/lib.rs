// Copyright (C) 2026 Shreyas 
// SPDX-License-Identifier: GPL-3.0-or-later

//! The only code in Hipparchus allowed to use the network, and only when
//! the user asks: data pack downloads, satellite orbit refresh, comet and
//! asteroid elements, weather forecasts.
//!
//! Rules for everything added here: HTTPS only; timeouts and size limits
//! on every request; data packs installed only after their SHA-256
//! checksum and minisign signature match; every action names the host it
//! contacts before it runs.
//!
//! Not written yet: this crate is a placeholder in the workspace layout.
