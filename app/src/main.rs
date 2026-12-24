// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpSecMap desktop app, written in Rust with egui.
//!
//! Every rule stays in the library: layout, statuses, encryption and files.
//! This binary draws what the library computes and passes on what the user
//! does (ADR 0003). There is no web view, so
//! passwords and decrypted maps live only in buffers the app can clear.

// No console window behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod files;
mod flow;
mod graph;
mod panels;
mod secret;
mod templates;
mod theme;

use editor::Editor;
use eframe::egui;
use zeroizing_alloc::ZeroAlloc;

/// Every block of memory is cleared when it is freed: the short-lived copies
/// that egui, the JSON parser and the file dialogs make of a password or a
/// decrypted map do not stay behind in freed memory. `Zeroizing` still clears
/// the long-lived buffers as soon as they are dropped.
#[global_allocator]
static ALLOCATOR: ZeroAlloc<std::alloc::System> = ZeroAlloc(std::alloc::System);

/// The whole app: one map in an editor, and the File menu.
#[derive(Default)]
struct App {
    editor: Editor,
    forms: panels::Forms,
    graph: graph::GraphView,
    files: files::Files,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                self.files.menu(ui, &mut self.editor);
                self.add_menu(ui);
                self.files.status(ui, &self.editor);
            });
        });
        panels::show(ui, &mut self.editor, &mut self.forms, &mut self.graph);
        self.files.dialogs(ui.ctx(), &mut self.editor);
    }
}

impl App {
    /// The Add menu: a resource of your own, or any template.
    fn add_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Add", |ui| {
            if ui.button("Resource…").clicked() {
                let at = ui.ctx().content_rect().center();
                self.graph.new_resource(at);
            }
            ui.separator();
            for template in templates::TEMPLATES {
                if ui
                    .button(template.label)
                    .on_hover_text(template.summary)
                    .clicked()
                {
                    // A refusal stays in the editor, shown at the top.
                    let _ = self.editor.apply_template(template);
                }
            }
        });
    }
}

/// A crash must not write the process's memory, with its passwords and maps,
/// to a core dump. This also stops other processes of the same user from
/// reading the app's memory through `ptrace` without root.
fn forbid_core_dumps() {
    #[cfg(target_os = "linux")]
    if let Err(error) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        eprintln!("opsecmap: could not turn off core dumps: {error}");
    }
}

fn main() -> eframe::Result {
    forbid_core_dumps();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OpSecMap")
            .with_app_id("io.github.onyks_os.OpSecMap.App")
            .with_inner_size([1100.0, 750.0]),
        ..Default::default()
    };
    eframe::run_native(
        "OpSecMap",
        options,
        Box::new(|creation| {
            theme::install(&creation.egui_ctx);
            Ok(Box::<App>::default())
        }),
    )
}
