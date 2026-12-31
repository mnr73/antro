//! The window's side of the core socket. It starts a core when none is listening and
//! reconnects whenever the connection drops.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};

use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::{mpsc, oneshot, watch},
    task::AbortHandle,
};

use super::{remote::Remote, socket};

const CONNECT_PATIENCE: Duration = Duration::from_secs(15);

pub enum Notice {
    Event(Value),
    /// (Re)connected; `outdated` while an older core is still finishing its work.
    Connected {
        outdated: bool,
    },
}

type Reply = Result<Value, Value>;
type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Reply>>>>;
type Sender = Option<mpsc::Sender<String>>;

fn locked(pending: &Pending) -> MutexGuard<'_, HashMap<u64, oneshot::Sender<Reply>>> {
    pending.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unreachable_core() -> Value {
    json!({ "kind": "core", "message": "The Antro core is not reachable. See core.log in the data folder." })
}

#[derive(Clone)]
pub struct Client {
    next_id: Arc<AtomicU64>,
    pending: Pending,
    sender: watch::Receiver<Sender>,
    task: Option<AbortHandle>,
}

impl Client {
    fn idle() -> (Self, watch::Sender<Sender>) {
        let (publish, sender) = watch::channel(None);
        let client = Self {
            next_id: Arc::new(AtomicU64::new(1)),
            pending: Arc::default(),
            sender,
            task: None,
        };
        (client, publish)
    }

    /// `exe` is what to launch when no core answers; `build` is this window's own.
    pub fn start(
        data_dir: PathBuf,
        exe: Option<PathBuf>,
        build: u64,
        notify: impl Fn(Notice) + Send + Sync + 'static,
    ) -> Self {
        let (mut client, publish) = Self::idle();
        let own = client.clone();
        let task = tokio::spawn(async move {
            loop {
                match connect(&data_dir, exe.as_deref()).await {
                    Some(stream) => {
                        let (reader, writer) = stream.into_split();
                        own.session(reader, writer, build, &publish, &notify).await;
                    }
                    None => tokio::time::sleep(Duration::from_secs(2)).await,
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        });
        client.task = Some(task.abort_handle());
        client
    }

    /// A core on a server. It is never asked to make way for a newer build: its agents are
    /// not this window's to interrupt.
    pub fn remote(remote: Remote, notify: impl Fn(Notice) + Send + Sync + 'static) -> Self {
        let (mut client, publish) = Self::idle();
        let own = client.clone();
        let task = tokio::spawn(async move {
            loop {
                match remote.bridge().spawn() {
                    Ok(mut ssh) => {
                        if let (Some(out), Some(input)) = (ssh.stdout.take(), ssh.stdin.take()) {
                            own.session(out, input, 0, &publish, &notify).await;
                        }
                        let _ = ssh.kill().await;
                    }
                    Err(err) => eprintln!("could not run ssh: {err}"),
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
        client.task = Some(task.abort_handle());
        client
    }

    /// Ends the connection; calls still waiting fail.
    pub fn stop(&self) {
        if let Some(task) = &self.task {
            task.abort();
        }
        locked(&self.pending).clear();
    }

    pub async fn call(&self, method: &str, params: Value) -> Reply {
        let mut ready = self.sender.clone();
        let sender = tokio::time::timeout(CONNECT_PATIENCE, ready.wait_for(Option::is_some))
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|s| s.clone())
            .ok_or_else(unreachable_core)?;
        self.request(&sender, method, params).await
    }

    async fn request(&self, sender: &mpsc::Sender<String>, method: &str, params: Value) -> Reply {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        locked(&self.pending).insert(id, tx);
        let line = json!({ "id": id, "method": method, "params": params });
        if sender.send(format!("{line}\n")).await.is_err() {
            locked(&self.pending).remove(&id);
            return Err(unreachable_core());
        }
        rx.await.unwrap_or_else(|_| Err(unreachable_core()))
    }

    /// Runs one connection until it drops.
    async fn session(
        &self,
        reader: impl AsyncRead + Unpin,
        mut writer: impl AsyncWrite + Unpin + Send + 'static,
        build: u64,
        publish: &watch::Sender<Sender>,
        notify: &(impl Fn(Notice) + Send + Sync + 'static),
    ) {
        let (sender, mut queue) = mpsc::channel::<String>(64);
        let write = tokio::spawn(async move {
            while let Some(line) = queue.recv().await {
                if writer.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });

        let mut lines = BufReader::new(reader).lines();
        let hello = self.request(&sender, "hello", json!({ "build": build }));
        tokio::pin!(hello);
        let mut greeted = false;
        loop {
            tokio::select! {
                reply = &mut hello, if !greeted => {
                    greeted = true;
                    let Ok(core) = reply else { break };
                    let outdated = core["build"].as_u64().is_some_and(|theirs| theirs < build);
                    // An idle older core is about to exit; wait for its successor.
                    if !(outdated && core["busy"] == 0) {
                        let _ = publish.send(Some(sender.clone()));
                        notify(Notice::Connected { outdated });
                    }
                }
                line = lines.next_line() => {
                    let Ok(Some(line)) = line else { break };
                    let Ok(mut message) = serde_json::from_str::<Value>(&line) else { continue };
                    if let Some(event) = message.get_mut("event") {
                        notify(Notice::Event(event.take()));
                        continue;
                    }
                    let waiting = message["id"].as_u64().and_then(|id| locked(&self.pending).remove(&id));
                    if let Some(tx) = waiting {
                        let reply = match message.get_mut("err") {
                            Some(err) => Err(err.take()),
                            None => Ok(message["ok"].take()),
                        };
                        let _ = tx.send(reply);
                    }
                }
            }
        }
        let _ = publish.send(None);
        // Dropping the senders fails every call still waiting.
        locked(&self.pending).clear();
        write.abort();
    }
}

/// Connects, launching a core first if nothing answers.
async fn connect(data_dir: &Path, exe: Option<&Path>) -> Option<UnixStream> {
    let started = Instant::now();
    let mut launched: Option<Instant> = None;
    while started.elapsed() < CONNECT_PATIENCE {
        if let Ok(stream) = UnixStream::connect(socket(data_dir)).await {
            return Some(stream);
        }
        // Again after a while: an exiting core still holds the lock for a moment.
        if let Some(exe) = exe {
            if launched.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
                launched = Some(Instant::now());
                let status = Command::new(exe)
                    .arg("--launch-core")
                    .arg(data_dir)
                    .status();
                if let Err(err) = status {
                    eprintln!("could not start the core: {err}");
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    None
}
