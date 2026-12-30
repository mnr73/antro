pub mod db;
pub mod error;
pub mod events;
pub mod projects;
pub mod repo;
pub mod secrets;
pub mod sessions;
pub mod settings;

mod commands;

use tauri::{Emitter, Manager};

use crate::events::{EventBus, UI_CHANNEL};

pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub bus: EventBus,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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

            app.manage(AppState { db, bus });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_projects,
            commands::create_project,
            commands::update_project,
            commands::delete_project,
            commands::inspect_path,
            commands::list_sessions,
            commands::get_setting,
            commands::set_setting,
            commands::emit_test_event,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Antro");
}
