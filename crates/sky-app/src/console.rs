// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! On Windows the release program is built as a windowed one, so starting
//! it from the Start menu or a shortcut opens no console window behind it.
//! Started from a terminal, it attaches to that terminal's console, so
//! `--help`, `--screenshot`, `--bench` and errors still print there. Output
//! sent to a file or a pipe goes there as before.

/// Attaches to the console of the program that started this one, if it
/// has one. Does nothing when there is none (started from the Start menu)
/// or when one is already attached (a debug build, which keeps its own).
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn attach_to_parent() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: AttachConsole takes a process id and no pointers, and has no
    // preconditions; it only fails, harmlessly, when the parent has no
    // console or this process already has one. This is the only unsafe
    // code in Hipparchus.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
pub fn attach_to_parent() {}
