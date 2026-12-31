pub mod accounts;
pub mod adapters;
pub mod core;
pub mod db;
pub mod error;
pub mod events;
pub mod manager;
pub mod permissions;
pub mod projects;
pub mod repo;
pub mod secrets;
pub mod session_repos;
pub mod sessions;
pub mod settings;
pub mod skills;
pub mod supervisor;
pub mod transcript;
pub mod usage;
pub mod workspace;
pub mod worktrees;

use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::{Emitter, Manager, State};

use crate::{
    core::{Client, Notice},
    events::UI_CHANNEL,
};

/// Connection state of the core, for the UI.
const CORE_CHANNEL: &str = "antro://core";

#[tauri::command]
async fn core_call(
    client: State<'_, Client>,
    method: String,
    params: Option<Value>,
) -> Result<Value, Value> {
    client.call(&method, params.unwrap_or_default()).await
}

/// Runs the core or its launcher if asked to on the command line, the window otherwise.
pub fn run() {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    let data_dir = args.next().map(PathBuf::from);
    let result = match (mode.as_ref().and_then(|m| m.to_str()), data_dir) {
        (Some("--core"), Some(dir)) => core::run(dir),
        (Some("--launch-core"), Some(dir)) => std::env::current_exe()
            .and_then(|exe| core::launch(&exe, &dir))
            .map_err(Into::into),
        _ => return window(),
    };
    if let Err(err) = result {
        eprintln!("antro core: {err}");
        std::process::exit(1);
    }
}

fn window() {
    // An AppImage's own binary disappears with its mount; launch the image instead.
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    let build = exe.as_deref().map_or(0, core::build_of);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            let handle = app.handle().clone();
            let client = tauri::async_runtime::block_on(async {
                Client::start(data_dir, exe, build, move |notice| {
                    let sent = match notice {
                        Notice::Event(event) => handle.emit(UI_CHANNEL, event),
                        Notice::Connected { outdated } => {
                            handle.emit(CORE_CHANNEL, json!({ "outdated": outdated }))
                        }
                    };
                    if let Err(err) = sent {
                        eprintln!("failed to emit event: {err}");
                    }
                })
            });
            app.manage(client);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core_call])
        .run(tauri::generate_context!())
        .expect("error while building Antro");
}
