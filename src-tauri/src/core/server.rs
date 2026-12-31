use std::{
    fs::{File, OpenOptions},
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use crate::appimage;
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    signal::unix::{signal, SignalKind},
    sync::{broadcast::error::RecvError, mpsc, Notify},
};

use super::{build_of, socket, Core};
use crate::{
    adapters::{claude::ClaudeCodeAdapter, codex::CodexAdapter, opencode::OpenCodeAdapter},
    db,
    error::Result,
    events::EventBus,
    manager::SessionManager,
    sessions,
};

/// With no window open and no agent working, the core has nothing left to do.
const IDLE_EXIT: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
struct Flags {
    clients: AtomicUsize,
    /// A newer build asked to take over once nothing is running.
    retire: AtomicBool,
    quit: Notify,
}

/// Starts the core detached from the caller: this short-lived process spawns it in its own
/// process group and exits, so killing the window's process tree does not reach it.
pub fn launch(exe: &Path, data_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(data_dir.join("core.log"))?;
    Command::new(exe)
        .arg("--core")
        .arg(data_dir)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0)
        .spawn()?;
    Ok(())
}

/// Entry point of the core process.
pub fn run(data_dir: PathBuf) -> std::result::Result<(), Box<dyn std::error::Error>> {
    // Before the runtime starts any thread. Everything the core spawns inherits this.
    let changes = appimage::host_changes(std::env::vars_os());
    // The launcher also moved into the bundle; detection runs in the working directory.
    if let Some(home) = std::env::var_os("HOME").filter(|_| !changes.is_empty()) {
        let _ = std::env::set_current_dir(home);
    }
    for (name, value) in changes {
        match value {
            Some(value) => std::env::set_var(name, value),
            None => std::env::remove_var(name),
        }
    }
    let build = std::env::current_exe().map_or(0, |exe| build_of(&exe));
    tokio::runtime::Runtime::new()?.block_on(serve(data_dir, build, IDLE_EXIT))?;
    Ok(())
}

/// The core of a server: it stays up with no window connected.
pub fn run_server(data_dir: PathBuf) -> std::result::Result<(), Box<dyn std::error::Error>> {
    tokio::runtime::Runtime::new()?.block_on(serve(data_dir, 0, Duration::MAX))?;
    Ok(())
}

/// Joins standard input and output to the core's socket, starting the core if the service is
/// not running. This is what a window runs over SSH.
pub fn bridge(exe: &Path, data_dir: &Path) -> std::io::Result<()> {
    tokio::runtime::Runtime::new()?.block_on(async {
        let mut stream = UnixStream::connect(socket(data_dir)).await;
        if stream.is_err() {
            launch(exe, data_dir)?;
            for _ in 0..100 {
                tokio::time::sleep(Duration::from_millis(50)).await;
                stream = UnixStream::connect(socket(data_dir)).await;
                if stream.is_ok() {
                    break;
                }
            }
        }
        let (mut from_core, mut to_core) = stream?.into_split();
        let (mut input, mut output) = (tokio::io::stdin(), tokio::io::stdout());
        tokio::select! {
            sent = tokio::io::copy(&mut input, &mut to_core) => sent.map(drop),
            received = tokio::io::copy(&mut from_core, &mut output) => received.map(drop),
        }
    })?;
    // The read of standard input cannot be cancelled, and must not keep the process alive.
    std::process::exit(0);
}

/// Held for as long as the core lives, so there is one per data folder.
fn lock(data_dir: &Path) -> Result<Option<File>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join("core.lock"))?;
    Ok(file.try_lock().is_ok().then_some(file))
}

pub(super) async fn serve(data_dir: PathBuf, build: u64, idle_exit: Duration) -> Result<()> {
    std::fs::create_dir_all(&data_dir)?;
    let Some(_lock) = lock(&data_dir)? else {
        return Ok(());
    };
    let db = db::open(&data_dir.join("antro.db")).await?;
    sessions::recover(&db).await?;
    let bus = EventBus::new();
    let core = Arc::new(Core {
        sessions: SessionManager::new(
            db.clone(),
            bus.clone(),
            vec![
                Arc::new(ClaudeCodeAdapter::default()),
                Arc::new(OpenCodeAdapter::default()),
                Arc::new(CodexAdapter::default()),
            ],
        )
        .with_worktrees(data_dir.join("worktrees")),
        db,
        bus,
    });
    if let Some(mut ready) = core.sessions.ready() {
        let core = core.clone();
        tokio::spawn(async move {
            while let Some(id) = ready.recv().await {
                if let Err(err) = core.sessions.send_queued(&id).await {
                    eprintln!("could not send a queued message: {err}");
                }
            }
        });
    }

    let path = socket(&data_dir);
    // Left behind by a core that was killed; the lock says nobody is using it.
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;

    let flags = Arc::new(Flags::default());
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut last_needed = Instant::now();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let (stream, _) = accepted?;
                tokio::spawn(connection(stream, core.clone(), flags.clone(), build));
            }
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
            () = flags.quit.notified() => break,
            _ = tick.tick() => {
                let busy = core.sessions.busy().await.unwrap_or(1) > 0;
                if busy || flags.clients.load(Ordering::SeqCst) > 0 {
                    last_needed = Instant::now();
                }
                if !busy && (flags.retire.load(Ordering::SeqCst) || last_needed.elapsed() >= idle_exit) {
                    break;
                }
            }
        }
    }
    let _ = std::fs::remove_file(&path);
    core.sessions.stop_all().await;
    Ok(())
}

async fn connection(stream: UnixStream, core: Arc<Core>, flags: Arc<Flags>, build: u64) {
    flags.clients.fetch_add(1, Ordering::SeqCst);
    let (reader, mut writer) = stream.into_split();
    let (out, mut queue) = mpsc::channel::<Value>(1024);

    // Ends when the core does, which is what tells the window to reconnect.
    let mut events = core.bus.subscribe();
    let forward = out.clone();
    let events = tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    if forward.send(json!({ "event": event })).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Lagged(n)) => eprintln!("a window missed {n} events"),
                Err(RecvError::Closed) => break,
            }
        }
    });
    let write = tokio::spawn(async move {
        while let Some(message) = queue.recv().await {
            if writer
                .write_all(format!("{message}\n").as_bytes())
                .await
                .is_err()
            {
                break;
            }
        }
    });

    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(mut request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = request["id"].take();
        let params = request["params"].take();
        let method = request["method"].as_str().unwrap_or_default().to_owned();
        let (core, flags, out) = (core.clone(), flags.clone(), out.clone());
        tokio::spawn(async move {
            let reply = match method.as_str() {
                "hello" => {
                    if params["build"]
                        .as_u64()
                        .is_some_and(|theirs| theirs > build)
                    {
                        flags.retire.store(true, Ordering::SeqCst);
                    }
                    let busy = core.sessions.busy().await.unwrap_or(1);
                    json!({ "id": id, "ok": { "build": build, "busy": busy } })
                }
                "shutdown" => {
                    flags.quit.notify_one();
                    json!({ "id": id, "ok": null })
                }
                _ => match core.call(&method, &params).await {
                    Ok(value) => json!({ "id": id, "ok": value }),
                    Err(err) => json!({ "id": id, "err": err }),
                },
            };
            let _ = out.send(reply).await;
        });
    }

    events.abort();
    write.abort();
    flags.clients.fetch_sub(1, Ordering::SeqCst);
}
