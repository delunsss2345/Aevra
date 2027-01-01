// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! `arke.exe`. Everything is in the library (`arke_app`, `lib.rs`); this only starts it, so
//! tests and benchmarks can use the same code.

// Aevra preview opens as a GUI application; the log remains available in its own data directory.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    arke_app::run()
}
