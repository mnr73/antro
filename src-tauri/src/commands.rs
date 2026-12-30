use std::path::PathBuf;

use serde::Serialize;
use tauri::State;

use crate::{
    adapters::{AccountReport, Capabilities, Detection},
    error::{Error, Result},
    events::{AntroEvent, Decision, LogLevel},
    permissions::{self, PermissionRecord},
    projects::{self, Project, ProjectInput},
    repo::{self, PathInfo},
    sessions::{self, NewSession, Session},
    settings,
    transcript::{self, Entry},
    usage::{self, UsageSummary},
    AppState,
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
    for session in sessions::list(&state.db).await? {
        if session.project_id == id {
            state.sessions.delete(&session.id).await?;
        }
    }
    projects::delete(&state.db, &id).await
}

#[tauri::command]
pub async fn inspect_path(path: String) -> Result<PathInfo> {
    tauri::async_runtime::spawn_blocking(move || repo::inspect(&PathBuf::from(path)))
        .await
        .map_err(|e| Error::Invalid(format!("inspection failed: {e}")))
}

#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>> {
    sessions::list(&state.db).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    id: &'static str,
    display_name: &'static str,
    capabilities: Capabilities,
    detection: Detection,
}

#[tauri::command]
pub async fn list_agents(state: State<'_, AppState>) -> Result<Vec<AgentInfo>> {
    let adapters = state.sessions.adapters().to_vec();
    tauri::async_runtime::spawn_blocking(move || {
        adapters
            .iter()
            .map(|a| AgentInfo {
                id: a.id(),
                display_name: a.display_name(),
                capabilities: a.capabilities(),
                detection: a.detect(),
            })
            .collect()
    })
    .await
    .map_err(|e| Error::Invalid(format!("detection failed: {e}")))
}

#[tauri::command]
pub async fn create_session(state: State<'_, AppState>, input: NewSession) -> Result<Session> {
    state.sessions.create(input).await
}

#[tauri::command]
pub async fn send_message(
    state: State<'_, AppState>,
    session_id: String,
    text: String,
) -> Result<()> {
    state.sessions.send(&session_id, &text).await
}

#[tauri::command]
pub async fn stop_session(state: State<'_, AppState>, session_id: String) -> Result<()> {
    state.sessions.stop(&session_id).await
}

#[tauri::command]
pub async fn delete_session(state: State<'_, AppState>, session_id: String) -> Result<()> {
    state.sessions.delete(&session_id).await
}

#[tauri::command]
pub async fn get_transcript(state: State<'_, AppState>, session_id: String) -> Result<Vec<Entry>> {
    transcript::load(&state.db, &session_id).await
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

#[tauri::command]
pub async fn respond_permission(
    state: State<'_, AppState>,
    session_id: String,
    request_id: String,
    decision: Decision,
) -> Result<()> {
    state
        .sessions
        .respond(&session_id, &request_id, decision)
        .await
}

#[tauri::command]
pub async fn pending_permissions(state: State<'_, AppState>) -> Result<Vec<PermissionRecord>> {
    permissions::pending(&state.db).await
}

#[tauri::command]
pub async fn permission_log(state: State<'_, AppState>) -> Result<Vec<PermissionRecord>> {
    permissions::recent(&state.db).await
}

#[tauri::command]
pub async fn agent_account(state: State<'_, AppState>, agent: String) -> Result<AccountReport> {
    let adapter = state
        .sessions
        .adapters()
        .iter()
        .find(|a| a.id() == agent)
        .cloned()
        .ok_or(Error::NotFound)?;
    tauri::async_runtime::spawn_blocking(move || adapter.account())
        .await
        .map_err(|e| Error::Invalid(format!("account query failed: {e}")))?
        .ok_or_else(|| Error::Invalid("this agent has no account report".into()))?
        .map_err(Error::Invalid)
}

#[tauri::command]
pub async fn agent_usage(state: State<'_, AppState>, agent: String) -> Result<UsageSummary> {
    usage::summary(&state.db, &agent).await
}
