//! The desktop window: one client of a core, on this machine or on a server over SSH.

use std::{path::PathBuf, sync::Mutex, sync::PoisonError};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{
    core::{self, Client, Notice, Remote},
    events::UI_CHANNEL,
    local_config,
};

/// Connection state of the core, for the UI.
const CORE_CHANNEL: &str = "antro://core";

struct Link {
    client: Client,
    /// The SSH destination, or `None` for this machine.
    remote: Option<String>,
}

struct Window {
    link: Mutex<Link>,
    data_dir: PathBuf,
    exe: Option<PathBuf>,
    build: u64,
}

impl Window {
    fn client(&self) -> Client {
        self.link
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .client
            .clone()
    }
}

fn forward(handle: AppHandle) -> impl Fn(Notice) + Send + Sync + 'static {
    move |notice| {
        let sent = match notice {
            Notice::Event(event) => handle.emit(UI_CHANNEL, event),
            Notice::Connected { outdated } => {
                handle.emit(CORE_CHANNEL, json!({ "outdated": outdated }))
            }
        };
        if let Err(err) = sent {
            eprintln!("failed to emit event: {err}");
        }
    }
}

#[tauri::command]
async fn core_call(
    window: State<'_, Window>,
    method: String,
    params: Option<Value>,
) -> Result<Value, Value> {
    window
        .client()
        .call(&method, params.unwrap_or_default())
        .await
}

/// Points the window at another machine. Agents keep running on the one left behind.
#[tauri::command]
async fn connect_machine(
    app: AppHandle,
    window: State<'_, Window>,
    destination: Option<String>,
) -> Result<(), String> {
    let current = window
        .link
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remote
        .clone();
    if current == destination {
        return Ok(());
    }
    let client = match &destination {
        // Checked first, so a wrong address is reported instead of retried in silence.
        Some(destination) => {
            let remote = Remote::new(destination)?;
            remote.check().await?;
            Client::remote(remote, forward(app))
        }
        None => Client::start(
            window.data_dir.clone(),
            window.exe.clone(),
            window.build,
            forward(app),
        ),
    };
    let mut link = window.link.lock().unwrap_or_else(PoisonError::into_inner);
    link.client.stop();
    *link = Link {
        client,
        remote: destination,
    };
    Ok(())
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

#[tauri::command]
fn local_config(app: AppHandle) -> Result<Value, String> {
    let dir = config_dir(&app)?;
    let sounds: serde_json::Map<_, _> = local_config::sounds(&dir)
        .into_iter()
        .map(|(kind, file)| (kind.to_owned(), file.into()))
        .collect();
    Ok(json!({
        "preferences": local_config::preferences(&dir)?,
        "sounds": sounds,
        "skillsDir": local_config::skills_dir(&dir),
    }))
}

#[tauri::command]
fn set_preferences(app: AppHandle, preferences: Value) -> Result<(), String> {
    local_config::set_preferences(&config_dir(&app)?, &preferences)
}

#[tauri::command]
fn read_sound(app: AppHandle, kind: String) -> Result<tauri::ipc::Response, String> {
    local_config::sound(&config_dir(&app)?, &kind).map(tauri::ipc::Response::new)
}

#[tauri::command]
fn set_sound(app: AppHandle, kind: String, format: String, data: Vec<u8>) -> Result<(), String> {
    local_config::set_sound(&config_dir(&app)?, &kind, &format, &data)
}

#[tauri::command]
fn remove_sound(app: AppHandle, kind: String) -> Result<(), String> {
    local_config::remove_sound(&config_dir(&app)?, &kind)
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
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            let handle = app.handle().clone();
            if let Err(err) = config_dir(&handle)
                .and_then(|dir| local_config::write_skills(&dir).map_err(|e| e.to_string()))
            {
                eprintln!("could not write Antro's skills: {err}");
            }
            let client = tauri::async_runtime::block_on(async {
                Client::start(data_dir.clone(), exe.clone(), build, forward(handle))
            });
            app.manage(Window {
                link: Mutex::new(Link {
                    client,
                    remote: None,
                }),
                data_dir,
                exe,
                build,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core_call,
            connect_machine,
            local_config,
            set_preferences,
            read_sound,
            set_sound,
            remove_sound
        ])
        .run(tauri::generate_context!())
        .expect("error while building Antro");
}
