// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpSecMap desktop preview: a Tauri window over the OpSecMap library.
//!
//! Every rule stays in the library; the web view only shows what the commands
//! below return and sends back what the user does (ADR 0003). Each command is
//! a thin wrapper over [`AppState`], which the tests call without a window.

// No console window behind the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod state;

use state::{new_password, AppState, EvaluationView, MapView, PickedFile, UiError};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use zeroize::Zeroizing;

// Tauri hands commands their arguments, `State` included, by value.
#[allow(clippy::needless_pass_by_value)]
mod commands {
    use super::{
        new_password, AppHandle, AppState, DialogExt, EvaluationView, MapView, PickedFile, State,
        UiError, Zeroizing,
    };

    // The file commands are `async`: Tauri then runs them off the main
    // thread, where a blocking native dialog does not freeze the window.
    // The dialog belongs to Rust; the web view only ever learns a file name.

    /// Shows the open dialog and reads the chosen file; `None` if cancelled.
    #[tauri::command]
    pub async fn pick_file_to_open(
        app: AppHandle,
        state: State<'_, AppState>,
    ) -> Result<Option<PickedFile>, UiError> {
        let Some(chosen) = app.dialog().file().blocking_pick_file() else {
            return Ok(None);
        };
        state.pick(&chosen.into_path()?).map(Some)
    }

    /// Opens the file read by `pick_file_to_open`.
    #[tauri::command]
    pub async fn open_picked(
        state: State<'_, AppState>,
        password: Option<String>,
    ) -> Result<MapView, UiError> {
        // Moved into a buffer cleared on drop as soon as it arrives.
        let password = password.map(Zeroizing::new);
        state.open_picked(password.as_ref())
    }

    /// Checks the new password, then shows the save dialog and writes the
    /// encrypted map; `None` if cancelled.
    #[tauri::command]
    pub async fn save_as(
        app: AppHandle,
        state: State<'_, AppState>,
        password: String,
        repeat: String,
    ) -> Result<Option<String>, UiError> {
        let password = new_password(Zeroizing::new(password), &Zeroizing::new(repeat))?;
        let Some(chosen) = app
            .dialog()
            .file()
            .set_file_name("map.opsecmap")
            .blocking_save_file()
        else {
            return Ok(None);
        };
        state.save_to(&chosen.into_path()?, &password).map(Some)
    }

    /// Shows the save dialog and writes the map as plain JSON; `None` if
    /// cancelled.
    #[tauri::command]
    pub async fn export_as(
        app: AppHandle,
        state: State<'_, AppState>,
    ) -> Result<Option<String>, UiError> {
        let Some(chosen) = app
            .dialog()
            .file()
            .set_file_name("map.json")
            .blocking_save_file()
        else {
            return Ok(None);
        };
        state.export_to(&chosen.into_path()?).map(Some)
    }

    #[tauri::command]
    pub fn get_map(state: State<'_, AppState>) -> Result<MapView, UiError> {
        state.get_map()
    }

    #[tauri::command]
    pub fn add_resource(
        state: State<'_, AppState>,
        id: String,
        label: String,
    ) -> Result<MapView, UiError> {
        state.add_resource(id, label)
    }

    #[tauri::command]
    pub fn add_route(
        state: State<'_, AppState>,
        id: String,
        target: String,
        prerequisites: Vec<String>,
        label: String,
    ) -> Result<MapView, UiError> {
        state.add_route(id, target, prerequisites, label)
    }

    #[tauri::command]
    pub fn set_coverage(
        state: State<'_, AppState>,
        id: String,
        coverage: String,
    ) -> Result<MapView, UiError> {
        state.set_coverage(id, &coverage)
    }

    #[tauri::command]
    pub fn remove_resource(state: State<'_, AppState>, id: String) -> Result<MapView, UiError> {
        state.remove_resource(id)
    }

    #[tauri::command]
    pub fn remove_route(state: State<'_, AppState>, id: String) -> Result<MapView, UiError> {
        state.remove_route(id)
    }

    #[tauri::command]
    pub fn evaluate(
        state: State<'_, AppState>,
        initial: Vec<String>,
        excluded: Vec<String>,
    ) -> Result<EvaluationView, UiError> {
        state.evaluate(initial, excluded)
    }
}

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        // Used from Rust only: the capabilities grant the web view none of
        // its commands.
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_map,
            commands::add_resource,
            commands::add_route,
            commands::set_coverage,
            commands::remove_resource,
            commands::remove_route,
            commands::evaluate,
            commands::pick_file_to_open,
            commands::open_picked,
            commands::save_as,
            commands::export_as,
        ])
        .run(tauri::generate_context!())
}
