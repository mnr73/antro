use std::path::PathBuf;

use tauri::State;

use crate::{
    error::{Error, Result},
    events::{AntroEvent, LogLevel},
    projects::{self, Project, ProjectInput},
    repo::{self, PathInfo},
    sessions::{self, SessionSummary},
    settings, AppState,
};

#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<Project>> {
    projects::list(&state.db).await
}

#[tauri::command]
pub async fn create_project(state: State<'_, AppState>, input: ProjectInput) -> Result<Project> {
    projects::create(&state.db, input).await
}

#[tauri::command]
pub async fn update_project(
    state: State<'_, AppState>,
    id: String,
    input: ProjectInput,
) -> Result<Project> {
    projects::update(&state.db, &id, input).await
}

#[tauri::command]
pub async fn delete_project(state: State<'_, AppState>, id: String) -> Result<()> {
    projects::delete(&state.db, &id).await
}

#[tauri::command]
pub async fn inspect_path(path: String) -> Result<PathInfo> {
    tauri::async_runtime::spawn_blocking(move || repo::inspect(&PathBuf::from(path)))
        .await
        .map_err(|e| Error::Invalid(format!("inspection failed: {e}")))
}

#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> Result<Vec<SessionSummary>> {
    sessions::list(&state.db).await
}

#[tauri::command]
pub async fn get_setting(state: State<'_, AppState>, key: String) -> Result<Option<String>> {
    settings::get(&state.db, &key).await
}

#[tauri::command]
pub async fn set_setting(state: State<'_, AppState>, key: String, value: String) -> Result<()> {
    settings::set(&state.db, &key, &value).await
}

/// Lets Settings verify the core → UI event path.
#[tauri::command]
pub fn emit_test_event(state: State<'_, AppState>, message: String) {
    state.bus.publish(AntroEvent::Log {
        session_id: None,
        level: LogLevel::Info,
        source: "settings".into(),
        message,
    });
}
