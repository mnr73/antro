pub mod adapters;
pub mod db;
pub mod error;
pub mod events;
pub mod manager;
pub mod permissions;
pub mod projects;
pub mod repo;
pub mod secrets;
pub mod sessions;
pub mod settings;
pub mod supervisor;
pub mod transcript;
pub mod usage;

mod commands;

use std::sync::Arc;

use tauri::{Emitter, Manager, RunEvent};

use crate::{
    adapters::claude::ClaudeCodeAdapter,
    events::{EventBus, UI_CHANNEL},
    manager::SessionManager,
};

pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub bus: EventBus,
    pub sessions: SessionManager,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let db_path = app.path().app_data_dir()?.join("antro.db");
            let db = tauri::async_runtime::block_on(db::open(&db_path))?;
            let bus = EventBus::new();

            let mut events = bus.subscribe();
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match events.recv().await {
                        Ok(event) => {
                            if let Err(err) = handle.emit(UI_CHANNEL, &event) {
                                eprintln!("failed to emit event: {err}");
                            }
                        }
                        Err(RecvError::Lagged(n)) => eprintln!("event bus dropped {n} events"),
                        Err(RecvError::Closed) => break,
                    }
                }
            });

            tauri::async_runtime::block_on(crate::sessions::recover(&db))?;
            let sessions = SessionManager::new(
                db.clone(),
                bus.clone(),
                vec![Arc::new(ClaudeCodeAdapter::default())],
            );
            app.manage(AppState { db, bus, sessions });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_projects,
            commands::create_project,
            commands::update_project,
            commands::delete_project,
            commands::inspect_path,
            commands::list_sessions,
            commands::list_agents,
            commands::create_session,
            commands::send_message,
            commands::stop_session,
            commands::delete_session,
            commands::get_transcript,
            commands::respond_permission,
            commands::pending_permissions,
            commands::permission_log,
            commands::agent_account,
            commands::agent_usage,
            commands::get_setting,
            commands::set_setting,
            commands::emit_test_event,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Antro")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    tauri::async_runtime::block_on(state.sessions.stop_all());
                }
            }
        });
}
