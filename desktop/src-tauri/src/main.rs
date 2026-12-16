// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpSecMap desktop preview: a Tauri window over the OpSecMap library.
//!
//! Every rule stays in the library; the web view only shows what the commands
//! below return and sends back what the user does (ADR 0003).

// No console window behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Answers the web view with the library's version, to show that the two
/// sides talk. A starting point for the real commands.
#[tauri::command]
fn ping() -> String {
    format!("OpSecMap {}", opsecmap::VERSION)
}

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping])
        .run(tauri::generate_context!())
}
