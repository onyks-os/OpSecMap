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

use state::{AppState, EvaluationView, MapView, UiError};
use tauri::State;

// Tauri hands commands their arguments, `State` included, by value.
#[allow(clippy::needless_pass_by_value)]
mod commands {
    use super::{AppState, EvaluationView, MapView, State, UiError};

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
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_map,
            commands::add_resource,
            commands::add_route,
            commands::set_coverage,
            commands::remove_resource,
            commands::remove_route,
            commands::evaluate,
        ])
        .run(tauri::generate_context!())
}
