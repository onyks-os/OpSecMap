// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The File menu: new, open, save and export, as the CLI's `open`, `save` and
//! `export` do them.
//!
//! Files go through the library: `read_map_file` and `write_map_file` keep the
//! 1 MiB limit and the atomic write, `encrypt` and `decrypt` do the crypto, and
//! the destination is checked with `check_writable` before the slow key
//! derivation. Passwords are typed into [`SecretText`], and the bytes of an
//! opened file wait for their password in a `Zeroizing` buffer. When a dialog
//! closes, the password fields' egui state, with its undo history, is dropped.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Id, RichText, Ui};
use opsecmap::{
    check_writable, decrypt, encrypt, from_json, into_text, is_encrypted, read_map_file, to_json,
    write_map_file, DependencyMap,
};
use zeroize::Zeroizing;

use crate::editor::Editor;
use crate::secret::SecretText;

/// What to do once the user agrees to drop unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Replace {
    New,
    Open,
}

/// The dialog on screen, if any.
#[derive(Debug, Default)]
enum Dialog {
    #[default]
    None,
    /// The map has unsaved changes and would be replaced.
    Discard(Replace),
    /// An encrypted file was chosen and waits for its password. A wrong
    /// password keeps the dialog open, to try again.
    Unlock {
        name: String,
        bytes: Zeroizing<Vec<u8>>,
        password: SecretText,
    },
    /// A new password for saving, typed twice.
    Save {
        path: PathBuf,
        password: SecretText,
        repeat: SecretText,
    },
    /// A last warning before writing the map without encryption.
    Export(PathBuf, Format),
}

/// What an export writes: the map's data, or a picture of its graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Json,
    Svg,
}

/// The File menu's state between frames.
#[derive(Debug, Default)]
pub struct Files {
    dialog: Dialog,
    /// The last success, such as "saved 3 resources…", shown next to the menu.
    notice: Option<String>,
}

/// The ids of the password fields, so their egui state can be dropped.
const PASSWORD: &str = "password";
const REPEAT: &str = "repeat";

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "the file".to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn counts(map: &DependencyMap) -> String {
    format!(
        "{} resources and {} routes",
        map.resources().len(),
        map.routes().len()
    )
}

/// Opens `bytes`, decrypting them with `password` if they are encrypted.
fn open_bytes(bytes: &[u8], password: Option<&str>) -> Result<DependencyMap, String> {
    if is_encrypted(bytes) {
        let password = password.ok_or("this file is encrypted: enter its password")?;
        let plaintext = decrypt(bytes, password.as_bytes()).map_err(|e| e.to_string())?;
        from_json(into_text(&plaintext).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    } else {
        from_json(into_text(bytes).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}

/// Encrypts `map` with `password` and writes it to `path`. The destination is
/// checked before the slow key derivation, as in the CLI.
fn save(map: &DependencyMap, path: &Path, password: &str) -> Result<String, String> {
    let text = Zeroizing::new(to_json(map).map_err(|e| e.to_string())?);
    check_writable(path).map_err(|e| e.to_string())?;
    let ciphertext = encrypt(text.as_bytes(), password.as_bytes()).map_err(|e| e.to_string())?;
    write_map_file(path, &ciphertext).map_err(|e| e.to_string())?;
    Ok(format!(
        "saved {} to {} (encrypted)",
        counts(map),
        file_name(path)
    ))
}

/// Writes `map` to `path` as plain JSON.
fn export(map: &DependencyMap, path: &Path) -> Result<String, String> {
    let text = Zeroizing::new(to_json(map).map_err(|e| e.to_string())?);
    write_map_file(path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(format!(
        "exported {} to {} (plain text, NOT ENCRYPTED)",
        counts(map),
        file_name(path)
    ))
}

/// Writes the graph as an SVG picture, as atomically as a map.
fn export_picture(editor: &Editor, path: &Path) -> Result<String, String> {
    let picture = Zeroizing::new(crate::svg::picture(editor));
    write_map_file(path, picture.as_bytes()).map_err(|e| e.to_string())?;
    Ok(format!(
        "exported a picture of {} to {} (NOT ENCRYPTED)",
        counts(editor.map()),
        file_name(path)
    ))
}

/// A new password must not be empty and must be typed twice the same.
fn check_new_password(password: &SecretText, repeat: &SecretText) -> Result<(), String> {
    if password.is_empty() {
        return Err("the password is empty".to_string());
    }
    if password != repeat {
        return Err("the two passwords do not match".to_string());
    }
    Ok(())
}

fn map_filter(dialog: rfd::FileDialog) -> rfd::FileDialog {
    dialog
        .add_filter("OpSecMap map", &["opsecmap", "json"])
        .add_filter("All files", &["*"])
}

const NEW: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::N);
const OPEN: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
const SAVE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);

impl Files {
    /// The File menu, for the window's top bar.
    pub fn menu(&mut self, ui: &mut Ui, editor: &mut Editor) {
        ui.menu_button("File", |ui| {
            let shortcut = |s| ui.ctx().format_shortcut(&s);
            let (new, open, save) = (shortcut(NEW), shortcut(OPEN), shortcut(SAVE));
            if ui
                .add(egui::Button::new("New map").shortcut_text(new))
                .clicked()
            {
                self.ask_replace(editor, Replace::New);
            }
            if ui
                .add(egui::Button::new("Open…").shortcut_text(open))
                .clicked()
            {
                self.ask_replace(editor, Replace::Open);
            }
            if ui
                .add(egui::Button::new("Save encrypted…").shortcut_text(save))
                .clicked()
            {
                self.pick_save();
            }
            if ui.button("Export as plain JSON…").clicked() {
                self.pick_export();
            }
            if ui
                .button("Export picture as SVG…")
                .on_hover_text("The graph as a picture, to print or put in a document")
                .clicked()
            {
                self.pick_picture();
            }
        });
    }

    /// A dialog is open: the window's shortcuts wait until it closes.
    #[must_use]
    pub fn busy(&self) -> bool {
        !matches!(self.dialog, Dialog::None)
    }

    /// Ctrl+N, Ctrl+O and Ctrl+S, as the File menu's items.
    pub fn shortcuts(&mut self, ctx: &egui::Context, editor: &mut Editor) {
        if ctx.input_mut(|i| i.consume_shortcut(&NEW)) {
            self.ask_replace(editor, Replace::New);
        } else if ctx.input_mut(|i| i.consume_shortcut(&OPEN)) {
            self.ask_replace(editor, Replace::Open);
        } else if ctx.input_mut(|i| i.consume_shortcut(&SAVE)) {
            self.pick_save();
        }
    }

    /// Whether there are unsaved changes, and the last notice, for the top
    /// bar after its menus.
    pub fn status(&self, ui: &mut Ui, editor: &Editor) {
        if editor.changed() {
            ui.label("• unsaved changes");
        }
        if let Some(notice) = &self.notice {
            ui.label(notice);
        }
    }

    /// Draws the open dialog, if any, and acts on its buttons.
    pub fn dialogs(&mut self, ctx: &egui::Context, editor: &mut Editor) {
        let choice = match &mut self.dialog {
            Dialog::None => return,
            Dialog::Discard(_) => discard_dialog(ctx),
            Dialog::Unlock { name, password, .. } => unlock_dialog(ctx, name, password),
            Dialog::Save {
                path,
                password,
                repeat,
            } => save_dialog(ctx, path, password, repeat),
            Dialog::Export(path, format) => export_dialog(ctx, path, *format),
        };
        match choice {
            Choice::Nothing => {}
            Choice::Cancel => self.close(ctx),
            Choice::Confirm => self.confirm(ctx, editor),
        }
    }

    /// Does what the open dialog asked for. On failure the message is shown
    /// and the dialog stays, so the user can try again or cancel.
    fn confirm(&mut self, ctx: &egui::Context, editor: &mut Editor) {
        let done = match &mut self.dialog {
            Dialog::None => return,
            Dialog::Discard(next) => {
                let next = *next;
                self.close(ctx);
                self.replace(editor, next);
                return;
            }
            Dialog::Unlock {
                name,
                bytes,
                password,
            } => match open_bytes(bytes, Some(password.expose())) {
                Ok(map) => {
                    self.notice = Some(format!("opened {} from {name}", counts(&map)));
                    editor.replace_map(map);
                    Ok(())
                }
                Err(message) => {
                    // A wrong password: keep the file, empty the field.
                    egui::TextBuffer::clear(password);
                    Err(message)
                }
            },
            Dialog::Save {
                path,
                password,
                repeat,
            } => check_new_password(password, repeat)
                .and_then(|()| save(editor.map(), path, password.expose()))
                .map(|message| {
                    self.notice = Some(message);
                    editor.mark_saved();
                }),
            Dialog::Export(path, Format::Json) => {
                export(editor.map(), path).map(|message| self.notice = Some(message))
            }
            Dialog::Export(path, Format::Svg) => {
                export_picture(editor, path).map(|message| self.notice = Some(message))
            }
        };
        match done {
            Ok(()) => self.close(ctx),
            Err(message) => editor.report(message),
        }
    }

    /// Closes the dialog: its passwords and file bytes are dropped, so
    /// cleared, and so is the egui state of the password fields.
    fn close(&mut self, ctx: &egui::Context) {
        self.dialog = Dialog::None;
        ctx.data_mut(|data| {
            data.remove::<egui::text_edit::TextEditState>(Id::unique(PASSWORD));
            data.remove::<egui::text_edit::TextEditState>(Id::unique(REPEAT));
        });
    }

    fn ask_replace(&mut self, editor: &mut Editor, next: Replace) {
        if editor.changed() {
            self.dialog = Dialog::Discard(next);
        } else {
            self.replace(editor, next);
        }
    }

    fn replace(&mut self, editor: &mut Editor, next: Replace) {
        match next {
            Replace::New => {
                editor.replace_map(DependencyMap::new());
                self.notice = Some("new empty map".to_string());
            }
            Replace::Open => {
                if let Some(path) = map_filter(rfd::FileDialog::new()).pick_file() {
                    self.open(editor, &path);
                }
            }
        }
    }

    fn open(&mut self, editor: &mut Editor, path: &Path) {
        let bytes = match read_map_file(path) {
            Ok(bytes) => Zeroizing::new(bytes),
            Err(e) => return editor.report(e.to_string()),
        };
        if is_encrypted(&bytes) {
            self.dialog = Dialog::Unlock {
                name: file_name(path),
                bytes,
                password: SecretText::new(),
            };
            return;
        }
        match open_bytes(&bytes, None) {
            Ok(map) => {
                self.notice = Some(format!("opened {} from {}", counts(&map), file_name(path)));
                editor.replace_map(map);
            }
            Err(message) => editor.report(message),
        }
    }

    fn pick_save(&mut self) {
        if let Some(path) = map_filter(rfd::FileDialog::new())
            .set_file_name("map.opsecmap")
            .save_file()
        {
            self.dialog = Dialog::Save {
                path,
                password: SecretText::new(),
                repeat: SecretText::new(),
            };
        }
    }

    fn pick_export(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("map.json")
            .save_file()
        {
            self.dialog = Dialog::Export(path, Format::Json);
        }
    }

    fn pick_picture(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("SVG picture", &["svg"])
            .set_file_name("map.svg")
            .save_file()
        {
            self.dialog = Dialog::Export(path, Format::Svg);
        }
    }
}

/// What the user did in a dialog this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Nothing,
    Confirm,
    Cancel,
}

/// The two buttons at the bottom of every dialog. Escape cancels too.
fn buttons(ui: &mut Ui, confirm: &str) -> Choice {
    let mut choice = Choice::Nothing;
    ui.horizontal(|ui| {
        if ui.button(confirm).clicked() {
            choice = Choice::Confirm;
        }
        if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            choice = Choice::Cancel;
        }
    });
    choice
}

/// A password field with a fixed id, so its egui state can be dropped later.
fn password_field(ui: &mut Ui, text: &mut SecretText, id: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .password(true)
            .id(Id::unique(id)),
    )
}

fn discard_dialog(ctx: &egui::Context) -> Choice {
    egui::Modal::new(Id::unique("discard"))
        .show(ctx, |ui| {
            ui.heading("Unsaved changes");
            ui.label("The map has changes that are not saved. Discard them?");
            buttons(ui, "Discard changes")
        })
        .inner
}

fn unlock_dialog(ctx: &egui::Context, name: &str, password: &mut SecretText) -> Choice {
    egui::Modal::new(Id::unique("unlock"))
        .show(ctx, |ui| {
            ui.heading(format!("Open {name}"));
            let label = ui.label("This file is encrypted. Password:");
            let field = password_field(ui, password, PASSWORD).labelled_by(label.id);
            // Focus the field when the dialog opens, but let Tab move on to
            // the buttons afterwards.
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            match buttons(ui, "Open") {
                Choice::Nothing if enter => Choice::Confirm,
                choice => choice,
            }
        })
        .inner
}

fn save_dialog(
    ctx: &egui::Context,
    path: &Path,
    password: &mut SecretText,
    repeat: &mut SecretText,
) -> Choice {
    egui::Modal::new(Id::unique("save"))
        .show(ctx, |ui| {
            ui.heading(format!("Save to {}", file_name(path)));
            ui.label("Choose a password. Without it the map cannot be opened again.");
            egui::Grid::new("save-passwords")
                .num_columns(2)
                .show(ui, |ui| {
                    let label = ui.label("Password:");
                    password_field(ui, password, PASSWORD).labelled_by(label.id);
                    ui.end_row();
                    let label = ui.label("Repeat it:");
                    password_field(ui, repeat, REPEAT).labelled_by(label.id);
                    ui.end_row();
                });
            buttons(ui, "Save")
        })
        .inner
}

fn export_dialog(ctx: &egui::Context, path: &Path, format: Format) -> Choice {
    let warning = match format {
        Format::Json => {
            "⚠ The file will NOT be encrypted: anyone who can read it sees the whole map."
        }
        Format::Svg => {
            "⚠ The picture will NOT be encrypted: anyone who can see it sees every \
             resource and route, with their names. Print it, or keep it where you keep \
             the map, and delete it when you are done."
        }
    };
    egui::Modal::new(Id::unique("export"))
        .show(ctx, |ui| {
            ui.heading(format!("Export to {}", file_name(path)));
            ui.label(RichText::new(warning).strong());
            buttons(ui, "Export without encryption")
        })
        .inner
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use eframe::egui::{text::CharIndex, TextBuffer as _};

    fn secret(text: &str) -> SecretText {
        let mut secret = SecretText::new();
        secret.insert_text(text, CharIndex(0));
        secret
    }

    fn sample() -> DependencyMap {
        let mut editor = Editor::default();
        editor.add_resource("email", "Test email").unwrap();
        editor.add_resource("phone", "Test phone").unwrap();
        from_json(&to_json(editor.map()).unwrap()).unwrap()
    }

    #[test]
    fn a_saved_map_opens_again_with_its_password_only() {
        let dir = std::env::temp_dir().join(format!("opsecmap-app-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.opsecmap");
        let message = save(&sample(), &path, "correct horse").unwrap();
        assert!(message.contains("2 resources"));

        let bytes = read_map_file(&path).unwrap();
        assert!(is_encrypted(&bytes));
        assert!(open_bytes(&bytes, Some("wrong")).is_err());
        assert!(open_bytes(&bytes, None).is_err());
        let opened = open_bytes(&bytes, Some("correct horse")).unwrap();
        assert_eq!(to_json(&opened).unwrap(), to_json(&sample()).unwrap());

        let plain = dir.join("map.json");
        assert!(export(&sample(), &plain).unwrap().contains("NOT ENCRYPTED"));
        let opened = open_bytes(&read_map_file(&plain).unwrap(), None).unwrap();
        assert_eq!(to_json(&opened).unwrap(), to_json(&sample()).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saving_to_a_missing_folder_fails_before_encrypting() {
        let path = Path::new("/nonexistent-opsecmap-folder/map.opsecmap");
        assert!(save(&sample(), path, "x").is_err());
    }

    #[test]
    fn a_new_password_is_typed_twice_and_not_empty() {
        assert!(check_new_password(&secret(""), &secret("")).is_err());
        assert!(check_new_password(&secret("a"), &secret("b")).is_err());
        assert!(check_new_password(&secret("pass"), &secret("pass")).is_ok());
    }

    #[test]
    fn closing_a_dialog_drops_the_password_fields_state() {
        let context = egui::Context::default();
        let mut files = Files {
            dialog: Dialog::Unlock {
                name: "map".to_string(),
                bytes: Zeroizing::new(b"OPSECMAP".to_vec()),
                password: secret("typed"),
            },
            notice: None,
        };
        let mut editor = Editor::default();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            files.dialogs(ui.ctx(), &mut editor);
        });
        output.textures_delta.clear();
        let id = Id::unique(PASSWORD);
        assert!(egui::text_edit::TextEditState::load(&context, id).is_some());
        files.close(&context);
        assert!(egui::text_edit::TextEditState::load(&context, id).is_none());
        assert!(matches!(files.dialog, Dialog::None));
    }
}
