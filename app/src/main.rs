// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpSecMap desktop app, written in Rust with egui.
//!
//! Every rule stays in the library: layout, statuses, encryption and files.
//! This binary draws what the library computes and passes on what the user
//! does (ADR 0003). Unlike the Tauri preview, there is no web view, so
//! passwords and decrypted maps live only in buffers the app can clear.

// No console window behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod panels;

use editor::Editor;
use eframe::egui;

/// The whole app: one map in an editor.
#[derive(Default)]
struct App {
    editor: Editor,
    forms: panels::Forms,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        panels::show(ui, &mut self.editor, &mut self.forms);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OpSecMap")
            .with_app_id("io.github.onyks_os.opsecmap")
            .with_inner_size([1100.0, 750.0]),
        ..Default::default()
    };
    eframe::run_native(
        "OpSecMap",
        options,
        Box::new(|_creation| Ok(Box::<App>::default())),
    )
}
