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
mod examples;
mod files;
mod graph;
mod panels;
mod secret;
mod sheet;
mod svg;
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
    /// Whether the side panel is reduced to a strip.
    reduced: bool,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                self.files.menu(ui, &mut self.editor);
                edit_menu(ui, &mut self.editor, &mut self.graph);
                self.add_menu(ui);
                self.files.status(ui, &self.editor);
            });
        });
        if examples::bar(ui, &mut self.editor) {
            self.files.start_over(&mut self.editor);
        }
        // Shortcuts wait while a dialog is open or a text field has the
        // keyboard: there Ctrl+Z undoes typing, as egui does by itself.
        if !self.files.busy() && !ui.ctx().text_edit_focused() {
            self.files.shortcuts(ui.ctx(), &mut self.editor);
            edit_shortcuts(ui.ctx(), &mut self.editor);
        }
        panels::show(
            ui,
            &mut self.editor,
            &mut self.forms,
            &mut self.graph,
            &mut self.reduced,
        );
        self.files.guard_close(ui.ctx(), &self.editor);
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

const UNDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
const REDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
const REDO_SHIFT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::Z,
);

/// The Edit menu: undo and redo changes to the map, and find a node.
fn edit_menu(ui: &mut egui::Ui, editor: &mut Editor, graph: &mut graph::GraphView) {
    ui.menu_button("Edit", |ui| {
        let undo = egui::Button::new("Undo").shortcut_text(ui.ctx().format_shortcut(&UNDO));
        if ui.add_enabled(editor.can_undo(), undo).clicked() {
            editor.undo();
        }
        let redo = egui::Button::new("Redo").shortcut_text(ui.ctx().format_shortcut(&REDO));
        if ui.add_enabled(editor.can_redo(), redo).clicked() {
            editor.redo();
        }
        ui.separator();
        let find = egui::Button::new("Find…").shortcut_text(ui.ctx().format_shortcut(&graph::FIND));
        if ui.add(find).clicked() {
            graph.open_search();
        }
    });
}

/// Ctrl+Z and Ctrl+Y (or Ctrl+Shift+Z), as the Edit menu's items.
fn edit_shortcuts(ctx: &egui::Context, editor: &mut Editor) {
    // The longer shortcut first: Ctrl+Z would also match Ctrl+Shift+Z.
    if ctx.input_mut(|i| i.consume_shortcut(&REDO_SHIFT) || i.consume_shortcut(&REDO)) {
        editor.redo();
    } else if ctx.input_mut(|i| i.consume_shortcut(&UNDO)) {
        editor.undo();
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

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::{edit_shortcuts, Editor};

    fn press(context: &egui::Context, editor: &mut Editor, key: egui::Key, shift: bool) {
        let modifiers = if shift {
            egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT)
        } else {
            egui::Modifiers::COMMAND
        };
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut output = context.run_ui(input, |ui| edit_shortcuts(ui.ctx(), editor));
        output.textures_delta.clear();
    }

    #[test]
    fn ctrl_z_undoes_and_ctrl_y_or_ctrl_shift_z_redo() {
        let context = egui::Context::default();
        let mut editor = Editor::default();
        editor
            .add_resource("email", "Test email")
            .expect("add must work");

        press(&context, &mut editor, egui::Key::Z, false);
        assert!(editor.map().resources().is_empty(), "Ctrl+Z undid the add");
        press(&context, &mut editor, egui::Key::Y, false);
        assert_eq!(editor.map().resources().len(), 1, "Ctrl+Y redid it");
        press(&context, &mut editor, egui::Key::Z, false);
        press(&context, &mut editor, egui::Key::Z, true);
        assert_eq!(editor.map().resources().len(), 1, "Ctrl+Shift+Z redid it");
    }
}
