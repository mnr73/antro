//! Session lifecycle: one agent process per active session, one task owning it.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::Duration,
};

use serde::Serialize;
use sqlx::SqlitePool;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Child,
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

use crate::{
    accounts::{self, Account},
    adapters::{
        AgentAdapter, Approval, Details, LaunchConfig, Output, TerminalSession, Translator,
    },
    error::{Error, Result},
    events::{AntroEvent, Decision, EventBus, LogLevel, Role, SessionState, ToolStatus},
    permissions::{self, NewRequest},
    projects, queue,
    session_repos::{self, Linked},
    sessions::{self, Created, NewSession, Session},
    supervisor,
    transcript::{self, Entry},
    usage,
    worktrees::Setup,
};

#[derive(Serialize)]
pub struct TerminalEntry {
    pub agent: &'static str,
    #[serde(rename = "accountId")]
    pub account_id: Option<String>,
    #[serde(flatten)]
    pub session: TerminalSession,
}

struct Live {
    generation: u64,
    input: mpsc::UnboundedSender<Command>,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
    /// Model and effort the process was started with.
    settings: (Option<String>, Option<String>),
}

enum Command {
    /// A user turn.
    Input(String),
    /// A message for the turn that is running.
    Steer {
        text: String,
        done: oneshot::Sender<Result<()>>,
    },
    Approval(Approval),
    Answer {
        request_id: String,
        decision: Decision,
        done: oneshot::Sender<Result<()>>,
    },
}

/// The agent is mid-turn, so it cannot take a new message.
fn is_busy(state: &str) -> bool {
    matches!(state, "running" | "waiting_approval")
}

type LiveMap = Arc<Mutex<HashMap<String, Live>>>;

fn locked(map: &LiveMap) -> MutexGuard<'_, HashMap<String, Live>> {
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct SessionManager {
    seen: Mutex<HashMap<String, i64>>,
    db: SqlitePool,
    bus: EventBus,
    adapters: Vec<Arc<dyn AgentAdapter>>,
    live: LiveMap,
    generation: AtomicU64,
    /// Serialises send, stop and delete so they cannot interleave.
    ops: tokio::sync::Mutex<()>,
    /// Sessions whose turn ended with messages still queued.
    ready: mpsc::UnboundedSender<String>,
    ready_rx: Mutex<Option<mpsc::UnboundedReceiver<String>>>,
    /// Where session worktrees are made.
    worktrees: PathBuf,
}

impl SessionManager {
    pub fn new(db: SqlitePool, bus: EventBus, adapters: Vec<Arc<dyn AgentAdapter>>) -> Self {
        let (ready, ready_rx) = mpsc::unbounded_channel();
        Self {
            ready,
            ready_rx: Mutex::new(Some(ready_rx)),
            seen: Mutex::default(),
            db,
            bus,
            adapters,
            live: LiveMap::default(),
            generation: AtomicU64::new(0),
            ops: tokio::sync::Mutex::new(()),
            worktrees: std::env::temp_dir().join("antro-worktrees"),
        }
    }

    pub fn with_worktrees(mut self, dir: PathBuf) -> Self {
        self.worktrees = dir;
        self
    }

    pub fn adapters(&self) -> &[Arc<dyn AgentAdapter>] {
        &self.adapters
    }

    fn adapter(&self, id: &str) -> Result<Arc<dyn AgentAdapter>> {
        self.adapters
            .iter()
            .find(|a| a.id() == id)
            .cloned()
            .ok_or_else(|| Error::Invalid(format!("agent '{id}' is not supported yet")))
    }

    /// The agent as signed in for `account`.
    pub async fn adapter_for(
        &self,
        agent: &str,
        account: Option<&str>,
    ) -> Result<Arc<dyn AgentAdapter>> {
        let base = self.adapter(agent)?;
        let Some(id) = account else {
            return Ok(base);
        };
        let account = accounts::get(&self.db, id).await?;
        if account.agent != agent {
            return Err(Error::Invalid(
                "that account belongs to another agent".into(),
            ));
        }
        base.for_account(account.config_dir.as_ref())
            .ok_or_else(|| Error::Invalid(format!("{agent} has one sign-in only")))
    }

    pub async fn add_account(&self, agent: &str, name: &str, config_dir: &str) -> Result<Account> {
        let base = self.adapter(agent)?;
        let default_dir = base
            .default_config_dir()
            .ok_or_else(|| Error::Invalid(format!("{agent} has one sign-in only")))?;
        accounts::add(&self.db, agent, name, config_dir, &default_dir).await
    }

    pub async fn create(&self, new: NewSession) -> Result<Created> {
        let adapter = self
            .adapter_for(
                &new.agent,
                sessions::choice(new.account_id.clone()).as_deref(),
            )
            .await?;
        if !new.linked.is_empty() && !adapter.capabilities().multi_dir {
            return Err(Error::Invalid(format!(
                "{} works in one folder only",
                adapter.display_name()
            )));
        }
        let (worktree, linked) = (new.worktree.clone(), new.linked.clone());
        let session = sessions::create(&self.db, new).await?;
        match self.set_up(&session, worktree, &linked).await {
            Ok(warnings) => Ok(Created {
                session: sessions::get(&self.db, &session.id).await?,
                warning: (!warnings.is_empty()).then(|| warnings.join("\n")),
            }),
            // All or nothing: a session missing a folder it was meant to have would be a trap.
            Err(err) => {
                session_repos::discard_new(&self.db, &session.id).await;
                sessions::delete(&self.db, &session.id).await?;
                Err(err)
            }
        }
    }

    async fn set_up(
        &self,
        session: &Session,
        worktree: Option<Setup>,
        linked: &[Linked],
    ) -> Result<Vec<String>> {
        let mut warnings = Vec::new();
        if let Some(setup) = worktree {
            let warning = session_repos::isolate(
                &self.db,
                &self.worktrees,
                &session.id,
                &session.cwd,
                &setup,
            )
            .await?;
            warnings.extend(warning);
        }
        for folder in linked {
            let warning =
                session_repos::attach(&self.db, &self.worktrees, &session.id, folder).await?;
            warnings.extend(warning);
        }
        Ok(warnings)
    }

    async fn ensure_idle(&self, session_id: &str) -> Result<()> {
        if is_busy(&sessions::get(&self.db, session_id).await?.state) {
            return Err(Error::Invalid(
                "wait for the current turn to finish first".into(),
            ));
        }
        Ok(())
    }

    /// Attaches a folder to a session. The next turn resumes the conversation with it.
    pub async fn attach(&self, session_id: &str, folder: &Linked) -> Result<Option<String>> {
        self.ensure_idle(session_id).await?;
        let session = sessions::get(&self.db, session_id).await?;
        if !self.adapter(&session.agent)?.capabilities().multi_dir {
            return Err(Error::Invalid("this agent works in one folder only".into()));
        }
        // Outside the lock: a setup command must not hold up other sessions.
        let warning = session_repos::attach(&self.db, &self.worktrees, session_id, folder).await?;
        let _guard = self.ops.lock().await;
        if self.ensure_idle(session_id).await.is_ok() {
            self.stop_locked(session_id).await;
        }
        Ok(warning)
    }

    pub async fn detach(&self, session_id: &str, repo_path: &str) -> Result<()> {
        let _guard = self.ops.lock().await;
        self.ensure_idle(session_id).await?;
        self.stop_locked(session_id).await;
        session_repos::detach(&self.db, session_id, repo_path).await
    }

    /// What the agent reports about a session's conversation. Starts its CLI, so it takes a
    /// few seconds.
    pub async fn details(&self, session_id: &str) -> Result<Details> {
        let session = sessions::get(&self.db, session_id).await?;
        let adapter = self
            .adapter_for(&session.agent, session.account_id.as_deref())
            .await?;
        let config = LaunchConfig {
            cwd: session.cwd.into(),
            model: session.model,
            effort: session.effort,
            approval: Approval::Ask,
            resume: session.native_session_id,
            add_dirs: session_repos::extra_dirs(&self.db, session_id).await?,
        };
        tokio::task::spawn_blocking(move || adapter.details(&config))
            .await
            .map_err(|e| Error::Invalid(format!("background task failed: {e}")))?
            .ok_or_else(|| Error::Invalid("this agent reports no session details".into()))?
            .map_err(Error::Invalid)
    }

    pub async fn terminal_sessions(&self) -> Result<Vec<TerminalEntry>> {
        let linked = sessions::native_ids(&self.db).await?;
        let mut sources: Vec<(Option<String>, Arc<dyn AgentAdapter>)> =
            self.adapters.iter().map(|a| (None, a.clone())).collect();
        for account in accounts::list(&self.db).await? {
            let adapter = self.adapter_for(&account.agent, Some(&account.id)).await?;
            sources.push((Some(account.id), adapter));
        }
        let found = tokio::task::spawn_blocking(move || {
            let mut found: Vec<_> = sources
                .iter()
                .flat_map(|(account_id, a)| {
                    let agent = a.id();
                    a.terminal_sessions()
                        .into_iter()
                        .map(move |session| TerminalEntry {
                            agent,
                            account_id: account_id.clone(),
                            session,
                        })
                })
                .collect();
            found.sort_by_key(|e| std::cmp::Reverse(e.session.updated_at));
            found
        })
        .await
        .map_err(|e| Error::Invalid(format!("could not read terminal sessions: {e}")))?;
        Ok(found
            .into_iter()
            .filter(|e| !linked.contains(&e.session.native_id))
            .collect())
    }

    /// Links a terminal conversation, creating a project for its folder if needed.
    pub async fn import(&self, agent: &str, native_id: &str) -> Result<Session> {
        let found = self
            .terminal_sessions()
            .await?
            .into_iter()
            .find(|e| e.agent == agent && e.session.native_id == native_id)
            .ok_or(Error::NotFound)?;
        let (account_id, found) = (found.account_id, found.session);
        let _guard = self.ops.lock().await;
        let project = projects::for_folder(&self.db, &found.cwd).await?;
        let session = sessions::create(
            &self.db,
            NewSession {
                project_id: project.id,
                agent: agent.into(),
                title: found.title,
                model: None,
                effort: None,
                account_id,
                ..Default::default()
            },
        )
        .await?;
        // Resuming only works from the folder the conversation started in.
        sessions::link(&self.db, &session.id, native_id, &found.cwd).await?;
        self.sync_locked(&session.id).await?;
        sessions::get(&self.db, &session.id).await
    }

    /// Copies the conversation in again if a terminal has added to it.
    async fn sync_locked(&self, session_id: &str) -> Result<()> {
        let session = sessions::get(&self.db, session_id).await?;
        let Some(native) = session.native_session_id.clone() else {
            return Ok(());
        };
        if is_busy(&session.state) {
            return Ok(());
        }
        let adapter = self
            .adapter_for(&session.agent, session.account_id.as_deref())
            .await?;
        let stamp = adapter.history_stamp(&native);
        if stamp.is_none() || self.seen(session_id) == stamp {
            return Ok(());
        }
        let history = tokio::task::spawn_blocking(move || adapter.history(&native))
            .await
            .map_err(|e| Error::Invalid(format!("could not read the history: {e}")))?;
        let Some(history) = history else {
            return Ok(());
        };
        let mark = history.terminal_mark;
        if mark.is_some() && mark != sessions::terminal_mark(&self.db, session_id).await? {
            // A process started before those messages would not know about them.
            self.stop_process(session_id).await;
            transcript::replace(&self.db, session_id, &history.entries).await?;
            sessions::set_terminal_mark(&self.db, session_id, mark.as_deref()).await?;
        }
        if let Some(stamp) = stamp {
            self.seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(session_id.into(), stamp);
        }
        Ok(())
    }

    /// The history stamp last copied from, so an unchanged file is not parsed again.
    fn seen(&self, session_id: &str) -> Option<i64> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(session_id)
            .copied()
    }

    pub async fn transcript(&self, session_id: &str) -> Result<Vec<Entry>> {
        let _guard = self.ops.lock().await;
        self.sync_locked(session_id).await?;
        transcript::load(&self.db, session_id).await
    }

    /// How many sessions have an agent in the middle of a turn.
    pub async fn busy(&self) -> Result<usize> {
        Ok(sessions::list(&self.db)
            .await?
            .iter()
            .filter(|s| is_busy(&s.state))
            .count())
    }

    /// Changes model or effort. The conversation stays: the next turn resumes it in a new
    /// process started with these settings.
    pub async fn configure(
        &self,
        session_id: &str,
        model: Option<String>,
        effort: Option<String>,
        approval: Option<String>,
    ) -> Result<()> {
        let _guard = self.ops.lock().await;
        if let Some(wanted) = approval {
            let agent = sessions::get(&self.db, session_id).await?.agent;
            let offered = self.adapter(&agent)?.capabilities().approvals;
            let Some(mode) = offered.iter().find(|a| a.name() == wanted) else {
                return Err(Error::Invalid(format!("{agent} has no `{wanted}` mode")));
            };
            sessions::set_approval(&self.db, session_id, &wanted).await?;
            // A running agent is told at once, in the middle of a turn too.
            if let Some(live) = locked(&self.live).get(session_id) {
                let _ = live.input.send(Command::Approval(*mode));
            }
        }
        // Model and effort apply from the next turn, which restarts the process.
        sessions::configure(&self.db, session_id, model, effort).await?;
        Ok(())
    }

    /// Keeps a message until the running turn ends; sends it at once if none is running.
    pub async fn queue_message(&self, session_id: &str, text: &str) -> Result<()> {
        if text.trim().is_empty() {
            return Err(Error::Invalid("message is empty".into()));
        }
        sessions::get(&self.db, session_id).await?;
        queue::add(&self.db, session_id, text).await?;
        self.send_queued(session_id).await
    }

    pub async fn queued(&self, session_id: &str) -> Result<Vec<queue::Queued>> {
        queue::list(&self.db, session_id).await
    }

    pub async fn unqueue(&self, session_id: &str, id: &str) -> Result<()> {
        queue::remove(&self.db, session_id, id).await
    }

    /// Sends the oldest queued message, unless the agent is busy.
    pub async fn send_queued(&self, session_id: &str) -> Result<()> {
        let _guard = self.ops.lock().await;
        if is_busy(&sessions::get(&self.db, session_id).await?.state) {
            return Ok(());
        }
        match queue::take(&self.db, session_id).await? {
            Some(text) => self.send_locked(session_id, &text).await,
            None => Ok(()),
        }
    }

    /// The sessions to call [`Self::send_queued`] for. Taken once, by whoever runs the queue.
    pub fn ready(&self) -> Option<mpsc::UnboundedReceiver<String>> {
        self.ready_rx
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Tells the agent something in the middle of its turn, without stopping it.
    pub async fn steer(&self, session_id: &str, text: &str) -> Result<()> {
        if text.trim().is_empty() {
            return Err(Error::Invalid("message is empty".into()));
        }
        let ended = || Error::Invalid("the turn just ended; send it as a message".into());
        let (done, taken) = oneshot::channel();
        locked(&self.live)
            .get(session_id)
            .ok_or_else(ended)?
            .input
            .send(Command::Steer {
                text: text.into(),
                done,
            })
            .map_err(|_| ended())?;
        taken.await.map_err(|_| ended())?
    }

    /// Sends one user turn, starting or resuming the agent process if needed.
    pub async fn send(&self, session_id: &str, text: &str) -> Result<()> {
        if text.trim().is_empty() {
            return Err(Error::Invalid("message is empty".into()));
        }
        let _guard = self.ops.lock().await;
        self.send_locked(session_id, text).await
    }

    async fn send_locked(&self, session_id: &str, text: &str) -> Result<()> {
        self.sync_locked(session_id).await?;
        let session = sessions::get(&self.db, session_id).await?;
        if is_busy(&session.state) {
            return Err(Error::Invalid("the agent is still working".into()));
        }
        let settings = (session.model.clone(), session.effort.clone());
        let outdated = locked(&self.live)
            .get(session_id)
            .is_some_and(|l| l.settings != settings);
        if outdated {
            self.stop_process(session_id).await;
        }
        let adapter = self
            .adapter_for(&session.agent, session.account_id.as_deref())
            .await?;
        let session_task = Task::new(
            self.db.clone(),
            self.bus.clone(),
            self.ready.clone(),
            &session,
        );

        let message_id = uuid::Uuid::new_v4().to_string();
        transcript::add_message(&self.db, session_id, &message_id, Role::User, text).await?;
        self.bus.publish(AntroEvent::MessageComplete {
            session_id: session_id.into(),
            message_id,
            role: Role::User,
            content: text.into(),
        });
        session_task.set_state(SessionState::Running).await?;

        let delivered = locked(&self.live)
            .get(session_id)
            .is_some_and(|l| l.input.send(Command::Input(text.into())).is_ok());
        if delivered {
            return Ok(());
        }

        let config = LaunchConfig {
            cwd: session.cwd.clone().into(),
            model: session.model.clone(),
            effort: session.effort.clone(),
            approval: session_task.approval,
            resume: session.native_session_id.clone(),
            add_dirs: session_repos::extra_dirs(&self.db, session_id).await?,
        };
        let child = match supervisor::spawn(adapter.command(&config)) {
            Ok(child) => child,
            Err(err) => {
                let message = format!("could not start {}: {err}", adapter.display_name());
                session_task.log(LogLevel::Error, &message);
                session_task.set_state(SessionState::Failed).await?;
                return Err(Error::Invalid(message));
            }
        };

        let generation = self.generation.fetch_add(1, Ordering::Relaxed);
        let (input, input_rx) = mpsc::unbounded_channel();
        let (stop, stop_rx) = oneshot::channel();
        let _ = input.send(Command::Input(text.into()));
        let translator = adapter.translator(session_id, &config);
        let live = self.live.clone();
        let id = session_id.to_owned();
        // Held across spawn so the task cannot try to deregister before it is registered.
        let mut map = locked(&self.live);
        let task = tokio::spawn(async move {
            session_task
                .drive(child, translator, input_rx, stop_rx)
                .await;
            let mut map = locked(&live);
            if map.get(&id).is_some_and(|l| l.generation == generation) {
                map.remove(&id);
            }
        });
        map.insert(
            session_id.into(),
            Live {
                generation,
                input,
                stop,
                task,
                settings,
            },
        );
        Ok(())
    }

    /// Relays the user's decision to the waiting agent.
    pub async fn respond(
        &self,
        session_id: &str,
        request_id: &str,
        decision: Decision,
    ) -> Result<()> {
        if decision == Decision::Cancelled {
            return Err(Error::Invalid("not a user decision".into()));
        }
        let gone = || Error::Invalid("the agent is no longer waiting for this".into());
        let (done, answered) = oneshot::channel();
        locked(&self.live)
            .get(session_id)
            .ok_or_else(gone)?
            .input
            .send(Command::Answer {
                request_id: request_id.into(),
                decision,
                done,
            })
            .map_err(|_| gone())?;
        answered.await.map_err(|_| gone())?
    }

    /// Ends the process and leaves the session as it was.
    async fn stop_process(&self, session_id: &str) {
        let Ok(before) = sessions::get(&self.db, session_id).await else {
            return;
        };
        if locked(&self.live).contains_key(session_id) {
            self.stop_locked(session_id).await;
            let _ = sqlx::query("UPDATE sessions SET state = ?2 WHERE id = ?1")
                .bind(session_id.to_owned())
                .bind(before.state)
                .execute(&self.db)
                .await;
        }
    }

    async fn stop_locked(&self, session_id: &str) {
        let live = locked(&self.live).remove(session_id);
        if let Some(live) = live {
            let _ = live.stop.send(());
            let _ = live.task.await;
        }
    }

    pub async fn stop(&self, session_id: &str) -> Result<()> {
        let _guard = self.ops.lock().await;
        sessions::get(&self.db, session_id).await?;
        self.stop_locked(session_id).await;
        Ok(())
    }

    pub async fn delete(&self, session_id: &str) -> Result<()> {
        let _guard = self.ops.lock().await;
        self.stop_locked(session_id).await;
        session_repos::remove_worktrees(&self.db, session_id).await?;
        sessions::delete(&self.db, session_id).await
    }

    /// Stops every agent; called when the app exits and before a project is removed.
    pub async fn stop_all(&self) {
        let _guard = self.ops.lock().await;
        let ids: Vec<String> = locked(&self.live).keys().cloned().collect();
        for id in ids {
            self.stop_locked(&id).await;
        }
    }
}

/// Everything the process task needs; it is the only writer of a live session.
struct Task {
    db: SqlitePool,
    bus: EventBus,
    ready: mpsc::UnboundedSender<String>,
    session_id: String,
    agent: String,
    account_id: Option<String>,
    model: Option<String>,
    cwd: String,
    approval: Approval,
    /// Permission requests the user has not answered.
    waiting: Vec<String>,
    /// Text streamed but not yet completed, kept so a stop does not lose it.
    partial: Vec<(String, String)>,
}

enum End {
    Stopped,
    Exited,
}

impl Task {
    fn new(
        db: SqlitePool,
        bus: EventBus,
        ready: mpsc::UnboundedSender<String>,
        session: &Session,
    ) -> Self {
        Self {
            db,
            bus,
            ready,
            session_id: session.id.clone(),
            agent: session.agent.clone(),
            account_id: session.account_id.clone(),
            model: session.model.clone(),
            partial: Vec::new(),
            cwd: session.cwd.clone(),
            approval: Approval::ALL
                .into_iter()
                .find(|a| a.name() == session.approval)
                .unwrap_or_default(),
            waiting: Vec::new(),
        }
    }

    fn log(&self, level: LogLevel, message: &str) {
        self.bus.publish(AntroEvent::Log {
            session_id: Some(self.session_id.clone()),
            level,
            source: self.agent.clone(),
            message: message.into(),
        });
    }

    async fn set_state(&self, state: SessionState) -> Result<()> {
        sessions::set_state(&self.db, &self.session_id, state).await?;
        self.bus.publish(AntroEvent::SessionStatus {
            session_id: self.session_id.clone(),
            state,
            agent: self.agent.clone(),
            model: self.model.clone(),
        });
        Ok(())
    }

    /// Persists, then publishes, so a reload never shows less than the UI did.
    async fn apply(&mut self, output: Output) -> Result<()> {
        match output {
            Output::NativeSession(id) => {
                sessions::set_native_id(&self.db, &self.session_id, &id).await?;
            }
            // Handled by the loop, which owns stdin.
            Output::Reply(_) => {}
            Output::TurnEnd { error: None } => {
                // Idle first: a message queued from here on is sent by whoever queued it.
                self.set_state(SessionState::Idle).await?;
                if !queue::list(&self.db, &self.session_id).await?.is_empty() {
                    let _ = self.ready.send(self.session_id.clone());
                }
            }
            Output::TurnEnd { error: Some(error) } => {
                self.log(LogLevel::Error, &error);
                self.set_state(SessionState::Failed).await?;
            }
            Output::Event(event) => {
                match &event {
                    AntroEvent::MessageDelta {
                        message_id,
                        text_delta,
                        ..
                    } => match self.partial.iter_mut().find(|(id, _)| id == message_id) {
                        Some((_, text)) => text.push_str(text_delta),
                        None => self.partial.push((message_id.clone(), text_delta.clone())),
                    },
                    AntroEvent::MessageComplete {
                        message_id,
                        role,
                        content,
                        ..
                    } => {
                        self.partial.retain(|(id, _)| id != message_id);
                        transcript::add_message(
                            &self.db,
                            &self.session_id,
                            message_id,
                            *role,
                            content,
                        )
                        .await?;
                    }
                    AntroEvent::ToolStart {
                        call_id,
                        name,
                        input,
                        ..
                    } => {
                        transcript::start_tool(&self.db, &self.session_id, call_id, name, input)
                            .await?;
                    }
                    AntroEvent::ToolEnd {
                        call_id,
                        status,
                        output,
                        ..
                    } => {
                        transcript::end_tool(&self.db, &self.session_id, call_id, *status, output)
                            .await?;
                    }
                    AntroEvent::Usage {
                        tokens_in,
                        tokens_out,
                        cost,
                        ..
                    } => {
                        usage::record(
                            &self.db,
                            &self.session_id,
                            &self.agent,
                            self.account_id.as_deref(),
                            *tokens_in,
                            *tokens_out,
                            *cost,
                        )
                        .await?;
                    }
                    AntroEvent::PermissionRequest {
                        request_id,
                        tool,
                        input,
                        description,
                        session_scope,
                        ..
                    } => {
                        permissions::record(
                            &self.db,
                            NewRequest {
                                session_id: &self.session_id,
                                request_id,
                                cwd: &self.cwd,
                                tool,
                                input,
                                description,
                                session_scope: session_scope.as_deref(),
                            },
                        )
                        .await?;
                        self.waiting.push(request_id.clone());
                        self.set_state(SessionState::WaitingApproval).await?;
                    }
                    AntroEvent::PermissionResolved {
                        request_id,
                        decision,
                        ..
                    } => {
                        permissions::decide(&self.db, &self.session_id, request_id, *decision)
                            .await?;
                        self.waiting.retain(|id| id != request_id);
                    }
                    _ => {}
                }
                let resolved = matches!(event, AntroEvent::PermissionResolved { .. });
                self.bus.publish(event);
                if resolved && self.waiting.is_empty() {
                    self.set_state(SessionState::Running).await?;
                }
            }
        }
        Ok(())
    }

    /// Returns what must be written back to the agent.
    async fn apply_line(&mut self, translator: &mut dyn Translator, line: &str) -> String {
        let mut replies = String::new();
        for output in translator.line(line) {
            if let Output::Reply(reply) = &output {
                replies.push_str(reply);
            } else if self.approves(&output) {
                match self.approve(translator, &output).await {
                    Ok(reply) => replies.push_str(&reply),
                    Err(err) => self.log(LogLevel::Error, &err.to_string()),
                }
            } else if let Err(err) = self.apply(output).await {
                self.log(LogLevel::Error, &err.to_string());
            }
        }
        replies
    }

    fn approves(&self, output: &Output) -> bool {
        self.approval == Approval::All
            && matches!(output, Output::Event(AntroEvent::PermissionRequest { .. }))
    }

    /// Allows a request without showing it, leaving it in the audit log.
    async fn approve(
        &mut self,
        translator: &mut dyn Translator,
        output: &Output,
    ) -> Result<String> {
        let Output::Event(AntroEvent::PermissionRequest {
            request_id,
            tool,
            input,
            description,
            ..
        }) = output
        else {
            return Ok(String::new());
        };
        let record = NewRequest {
            session_id: &self.session_id,
            request_id,
            cwd: &self.cwd,
            tool,
            input,
            description,
            session_scope: None,
        };
        permissions::record(&self.db, record).await?;
        permissions::decide(&self.db, &self.session_id, request_id, Decision::AllowAuto).await?;
        Ok(translator
            .answer(request_id, Decision::AllowAuto)
            .unwrap_or_default())
    }

    /// Records a mid-turn message, then returns the line that carries it.
    async fn steer(&mut self, translator: &mut dyn Translator, text: String) -> Result<String> {
        if !is_busy(&sessions::get(&self.db, &self.session_id).await?.state) {
            return Err(Error::Invalid(
                "the turn just ended; send it as a message".into(),
            ));
        }
        let line = translator
            .steer(&text)
            .ok_or_else(|| Error::Invalid("this agent cannot be told mid-turn".into()))?;
        self.apply(Output::Event(AntroEvent::MessageComplete {
            session_id: self.session_id.clone(),
            message_id: uuid::Uuid::new_v4().to_string(),
            role: Role::User,
            content: text,
        }))
        .await?;
        Ok(line)
    }

    /// Logs the decision, then returns the line that tells the agent.
    async fn answer(
        &mut self,
        translator: &mut dyn Translator,
        request_id: String,
        decision: Decision,
    ) -> Result<String> {
        let line = translator
            .answer(&request_id, decision)
            .ok_or_else(|| Error::Invalid("this request was already answered".into()))?;
        self.apply(Output::Event(AntroEvent::PermissionResolved {
            session_id: self.session_id.clone(),
            request_id,
            decision,
        }))
        .await?;
        Ok(line)
    }

    /// Closes whatever the process left open.
    async fn finish(&mut self, end: End, stderr: &str) -> Result<()> {
        for (message_id, content) in std::mem::take(&mut self.partial) {
            self.apply(Output::Event(AntroEvent::MessageComplete {
                session_id: self.session_id.clone(),
                message_id,
                role: Role::Assistant,
                content,
            }))
            .await?;
        }
        // Closed directly: going through `apply` would report the session running again.
        for request_id in std::mem::take(&mut self.waiting) {
            permissions::decide(&self.db, &self.session_id, &request_id, Decision::Cancelled)
                .await?;
            self.bus.publish(AntroEvent::PermissionResolved {
                session_id: self.session_id.clone(),
                request_id,
                decision: Decision::Cancelled,
            });
        }
        for call_id in transcript::running_tools(&self.db, &self.session_id).await? {
            self.apply(Output::Event(AntroEvent::ToolEnd {
                session_id: self.session_id.clone(),
                call_id,
                status: ToolStatus::Stopped,
                output: String::new(),
            }))
            .await?;
        }
        let busy = is_busy(&sessions::get(&self.db, &self.session_id).await?.state);
        match end {
            End::Stopped => self.set_state(SessionState::Stopped).await?,
            End::Exited if busy => {
                let detail = stderr.trim();
                self.log(
                    LogLevel::Error,
                    if detail.is_empty() {
                        "the agent exited before answering"
                    } else {
                        detail
                    },
                );
                self.set_state(SessionState::Failed).await?;
            }
            End::Exited => {}
        }
        Ok(())
    }

    async fn drive(
        mut self,
        mut child: Child,
        mut translator: Box<dyn Translator>,
        mut input: mpsc::UnboundedReceiver<Command>,
        mut stop: oneshot::Receiver<()>,
    ) {
        let pid = child.id();
        let (Some(mut stdin), Some(stdout), Some(mut stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            self.log(LogLevel::Error, "agent pipes are unavailable");
            supervisor::kill_tree(&mut child).await;
            return;
        };
        // Drained concurrently so a chatty stderr cannot block the agent.
        let errors = tokio::spawn(async move {
            let mut tail = Vec::new();
            let mut chunk = [0; 1024];
            while let Ok(n @ 1..) = stderr.read(&mut chunk).await {
                tail.extend_from_slice(&chunk[..n]);
                let excess = tail.len().saturating_sub(4096);
                tail.drain(..excess);
            }
            String::from_utf8_lossy(&tail).into_owned()
        });
        let mut lines = BufReader::new(stdout).lines();
        if let Err(err) = stdin.write_all(translator.start().as_bytes()).await {
            self.log(
                LogLevel::Error,
                &format!("could not reach the agent: {err}"),
            );
        }

        let end = loop {
            let outgoing = tokio::select! {
                _ = &mut stop => break End::Stopped,
                Some(command) = input.recv() => match command {
                    Command::Input(text) => translator.input(&text),
                    Command::Approval(approval) => {
                        self.approval = approval;
                        translator.set_approval(approval).unwrap_or_default()
                    }
                    Command::Steer { text, done } => {
                        match self.steer(translator.as_mut(), text).await {
                            Ok(line) => {
                                let _ = done.send(Ok(()));
                                line
                            }
                            Err(err) => {
                                let _ = done.send(Err(err));
                                continue;
                            }
                        }
                    }
                    Command::Answer { request_id, decision, done } => {
                        match self.answer(translator.as_mut(), request_id, decision).await {
                            Ok(line) => {
                                let _ = done.send(Ok(()));
                                line
                            }
                            Err(err) => {
                                let _ = done.send(Err(err));
                                continue;
                            }
                        }
                    }
                },
                line = lines.next_line() => match line {
                    Ok(Some(line)) => self.apply_line(translator.as_mut(), &line).await,
                    _ => break End::Exited,
                },
            };
            if let Err(err) = stdin.write_all(outgoing.as_bytes()).await {
                self.log(
                    LogLevel::Error,
                    &format!("could not reach the agent: {err}"),
                );
                break End::Exited;
            }
        };

        match end {
            End::Stopped => supervisor::kill_tree(&mut child).await,
            End::Exited => {
                drop(stdin);
                if tokio::time::timeout(Duration::from_secs(3), child.wait())
                    .await
                    .is_err()
                {
                    supervisor::kill_tree(&mut child).await;
                }
                supervisor::reap_group(pid);
            }
        }
        let stderr = tokio::time::timeout(Duration::from_secs(1), errors)
            .await
            .ok()
            .and_then(std::result::Result::ok)
            .unwrap_or_default();
        if let Err(err) = self.finish(end, &stderr).await {
            self.log(LogLevel::Error, &err.to_string());
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{adapters::claude::ClaudeCodeAdapter, db};

    /// A stand-in CLI: logs its arguments, then answers each input line.
    const FAKE: &str = r#"
echo "$@" >> args.log
# Like the real CLI, a resumed conversation keeps its id.
sid=native-1
for arg in "$@"; do case "$arg" in --resume=*) sid=${arg#--resume=} ;; esac; done
while read -r line; do
  echo '{"type":"system","subtype":"init","session_id":"'"$sid"'"}'
  case "$line" in
    *hang*)
      echo '{"type":"stream_event","event":{"type":"message_start","message":{"id":"m"}}}'
      echo '{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text"}}}'
      echo '{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"half"}}}'
      echo '{"type":"assistant","message":{"id":"t","content":[{"type":"tool_use","id":"c1","name":"Bash","input":{}}]}}'
      # A grandchild in its own session, as agent shell tools do.
      setsid sleep 60 &
      echo $! > child.pid
      wait ;;
    *crash*) echo boom >&2; exit 3 ;;
    *ask*)
      echo '{"type":"assistant","message":{"id":"q","content":[{"type":"tool_use","id":"c2","name":"Bash","input":{"command":"ls"}}]}}'
      echo '{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":"c2","input":{"command":"ls"}}}'
      read -r answer
      echo "$answer" >> answers.log
      echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"c2","content":"x"}]}}'
      echo '{"type":"result","subtype":"success","is_error":false}' ;;
    *)
      echo '{"type":"assistant","message":{"id":"a","content":[{"type":"text","text":"hi"}]}}'
      echo '{"type":"result","subtype":"success","is_error":false}' ;;
  esac
done
"#;

    async fn setup(dir: &Path) -> (SessionManager, String) {
        std::fs::write(dir.join("fake.sh"), FAKE).unwrap();
        let pool = db::open(&dir.join("antro.db")).await.unwrap();
        let project = projects::create(
            &pool,
            projects::ProjectInput {
                name: "p".into(),
                description: String::new(),
                path: dir.to_str().unwrap().into(),
                preferred_agent: None,
                preferred_model: None,
                account_id: None,
                instructions: String::new(),
            },
        )
        .await
        .unwrap();
        let adapter =
            ClaudeCodeAdapter::with_program("sh".into(), vec![dir.join("fake.sh").into()])
                .with_config_dir(dir.join("claude"));
        let manager = SessionManager::new(pool, EventBus::new(), vec![Arc::new(adapter)]);
        let session = manager
            .create(NewSession {
                project_id: project.id,
                agent: "claude".into(),
                title: String::new(),
                model: None,
                effort: None,
                account_id: None,
                ..Default::default()
            })
            .await
            .unwrap();
        (manager, session.session.id)
    }

    async fn until(mut done: impl AsyncFnMut() -> bool) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while !done().await {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("timed out");
    }

    async fn state(manager: &SessionManager, id: &str) -> String {
        sessions::get(&manager.db, id).await.unwrap().state
    }

    fn alive(pid: &str) -> bool {
        // A zombie is dead for our purposes.
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .is_ok_and(|s| !s.rsplit_once(')').unwrap().1.starts_with(" Z"))
    }

    #[tokio::test]
    async fn stop_kills_the_tree_and_resume_continues_the_native_session() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;

        manager.send(&id, "please hang").await.unwrap();
        let pid_file = dir.path().join("child.pid");
        until(async || std::fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))).await;
        let grandchild = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_owned();
        assert!(alive(&grandchild));
        assert!(manager.send(&id, "too soon").await.is_err());

        manager.stop(&id).await.unwrap();
        until(async || !alive(&grandchild)).await;
        assert_eq!(state(&manager, &id).await, "stopped");
        let entries = transcript::load(&manager.db, &id).await.unwrap();
        assert!(entries
            .iter()
            .any(|e| matches!(e, Entry::Message { content, .. } if content == "half")));
        assert!(entries.iter().any(|e| matches!(
            e,
            Entry::Tool {
                status: ToolStatus::Stopped,
                ..
            }
        )));

        manager.send(&id, "again").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        // A second turn reuses the live process.
        manager.send(&id, "more").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        let args = std::fs::read_to_string(dir.path().join("args.log")).unwrap();
        let launches: Vec<_> = args.lines().collect();
        assert_eq!(launches.len(), 2);
        assert!(!launches[0].contains("--resume"));
        assert!(launches[1].contains("--resume=native-1"));
        manager.stop_all().await;
    }

    #[tokio::test]
    async fn a_crash_fails_the_session_and_the_next_send_recovers() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;
        let mut events = manager.bus.subscribe();

        manager.send(&id, "crash").await.unwrap();
        until(async || state(&manager, &id).await == "failed").await;
        let mut logged = false;
        while let Ok(event) = events.try_recv() {
            logged |= matches!(event, AntroEvent::Log { message, .. } if message == "boom");
        }
        assert!(logged);

        manager.send(&id, "ok").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        manager.delete(&id).await.unwrap();
        assert!(transcript::load(&manager.db, &id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn approval_pauses_the_agent_and_is_audited() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;

        manager.send(&id, "ask").await.unwrap();
        until(async || state(&manager, &id).await == "waiting_approval").await;
        assert!(!dir.path().join("answers.log").exists());
        assert!(manager.send(&id, "too soon").await.is_err());
        assert_eq!(permissions::pending(&manager.db).await.unwrap().len(), 1);

        manager.respond(&id, "r1", Decision::Reject).await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        let answer = std::fs::read_to_string(dir.path().join("answers.log")).unwrap();
        assert!(answer.contains(r#""behavior":"deny""#), "{answer}");
        assert!(manager.respond(&id, "r1", Decision::Allow).await.is_err());
        assert!(transcript::load(&manager.db, &id)
            .await
            .unwrap()
            .iter()
            .any(|e| matches!(
                e,
                Entry::Tool {
                    status: ToolStatus::Denied,
                    ..
                }
            )));

        manager.delete(&id).await.unwrap();
        let log = permissions::recent(&manager.db).await.unwrap();
        assert_eq!(log[0].decision.as_deref(), Some("reject"));
    }

    #[tokio::test]
    async fn stopping_while_waiting_cancels_the_request() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;

        manager.send(&id, "ask").await.unwrap();
        until(async || state(&manager, &id).await == "waiting_approval").await;
        manager.stop(&id).await.unwrap();

        assert_eq!(state(&manager, &id).await, "stopped");
        assert!(permissions::pending(&manager.db).await.unwrap().is_empty());
        let log = permissions::recent(&manager.db).await.unwrap();
        assert_eq!(log[0].decision.as_deref(), Some("cancelled"));
        assert!(!dir.path().join("answers.log").exists());
        assert!(manager.respond(&id, "r1", Decision::Allow).await.is_err());
    }

    #[tokio::test]
    async fn terminal_sessions_import_and_stay_in_step() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, _) = setup(dir.path()).await;
        let history = dir.path().join("claude/projects/-x");
        std::fs::create_dir_all(&history).unwrap();
        let file = history.join("term-1.jsonl");
        let line = |uuid: &str, entry: &str, text: &str| {
            let record = serde_json::json!({
                "type": "user", "uuid": uuid, "entrypoint": entry, "cwd": dir.path(),
                "message": { "content": text },
            });
            format!("{record}\n")
        };
        std::fs::write(&file, line("1", "cli", "from the terminal")).unwrap();

        assert_eq!(manager.terminal_sessions().await.unwrap().len(), 1);
        let session = manager.import("claude", "term-1").await.unwrap();
        assert_eq!(session.title, "from the terminal");
        assert!(manager.terminal_sessions().await.unwrap().is_empty());
        assert_eq!(manager.transcript(&session.id).await.unwrap().len(), 1);

        manager.send(&session.id, "go on").await.unwrap();
        until(async || state(&manager, &session.id).await == "idle").await;
        let args = std::fs::read_to_string(dir.path().join("args.log")).unwrap();
        assert!(args.contains("--resume=term-1") && !args.contains("--fork"));

        // The terminal carries on; Antro picks it up and restarts its stale process.
        let more = std::fs::read_to_string(&file).unwrap() + &line("2", "cli", "more typing");
        tokio::time::sleep(Duration::from_millis(20)).await;
        std::fs::write(&file, more).unwrap();
        let entries = manager.transcript(&session.id).await.unwrap();
        assert!(
            matches!(entries.last(), Some(Entry::Message { content, .. }) if content == "more typing")
        );
        assert_eq!(state(&manager, &session.id).await, "idle");
        assert!(locked(&manager.live).is_empty());
        manager.stop_all().await;
    }

    #[tokio::test]
    async fn changing_model_and_effort_resumes_the_same_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;
        manager.send(&id, "one").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        manager
            .configure(&id, Some("opus".into()), Some("max".into()), None)
            .await
            .unwrap();
        manager.send(&id, "two").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        let args = std::fs::read_to_string(dir.path().join("args.log")).unwrap();
        let last = args.lines().last().unwrap();
        for flag in ["--model=opus", "--effort=max", "--resume=native-1"] {
            assert!(last.contains(flag), "{last}");
        }
        manager.stop_all().await;
    }

    #[tokio::test]
    #[ignore = "needs OpenCode and a free model"]
    async fn live_opencode_reject_then_resume() {
        use crate::adapters::opencode::OpenCodeAdapter;
        let dir = tempfile::tempdir().unwrap();
        let (_, _) = setup(dir.path()).await;
        let pool = db::open(&dir.path().join("antro.db")).await.unwrap();
        let project = projects::list(&pool).await.unwrap().remove(0);
        let manager = SessionManager::new(
            pool,
            EventBus::new(),
            vec![Arc::new(OpenCodeAdapter::default())],
        );
        let id = manager
            .create(NewSession {
                project_id: project.id,
                agent: "opencode".into(),
                title: "live".into(),
                model: Some("opencode/deepseek-v4.1-flash-free".into()),
                effort: Some("low".into()),
                account_id: None,
                ..Default::default()
            })
            .await
            .unwrap()
            .session
            .id;
        let turn = async |text: &str| {
            let mut asked = 0;
            manager.send(&id, text).await.unwrap();
            tokio::time::timeout(Duration::from_secs(150), async {
                loop {
                    match state(&manager, &id).await.as_str() {
                        "waiting_approval" => {
                            for r in permissions::pending(&manager.db).await.unwrap() {
                                manager
                                    .respond(&id, &r.request_id, Decision::Reject)
                                    .await
                                    .unwrap();
                                asked += 1;
                            }
                        }
                        "running" => {}
                        other => break assert_eq!(other, "idle"),
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            })
            .await
            .expect("turn did not finish");
            asked
        };
        let asked = turn("Remember the word walrus. Then run `mkdir refused_dir`.").await;
        assert!(asked >= 1);
        assert!(!dir.path().join("refused_dir").exists());

        manager.stop_all().await;
        turn("Which word did I ask you to remember? Reply with that word only.").await;
        let entries = transcript::load(&manager.db, &id).await.unwrap();
        let Some(Entry::Message { content, .. }) = entries.last() else {
            panic!("no reply: {entries:?}");
        };
        assert!(content.to_lowercase().contains("walrus"), "{content}");
        manager.stop_all().await;
    }

    #[tokio::test]
    #[ignore = "needs a signed-in Codex; uses quota"]
    async fn live_codex_reject_then_resume() {
        use crate::adapters::codex::CodexAdapter;
        let dir = tempfile::tempdir().unwrap();
        let (_, _) = setup(dir.path()).await;
        let pool = db::open(&dir.path().join("antro.db")).await.unwrap();
        let project = projects::list(&pool).await.unwrap().remove(0);
        let manager = SessionManager::new(
            pool,
            EventBus::new(),
            vec![Arc::new(CodexAdapter::default())],
        );
        let id = manager
            .create(NewSession {
                project_id: project.id,
                agent: "codex".into(),
                title: "live".into(),
                model: None,
                effort: Some("low".into()),
                account_id: None,
                ..Default::default()
            })
            .await
            .unwrap()
            .session
            .id;
        let turn = async |text: &str| {
            let mut asked = 0;
            manager.send(&id, text).await.unwrap();
            tokio::time::timeout(Duration::from_secs(150), async {
                loop {
                    match state(&manager, &id).await.as_str() {
                        "waiting_approval" => {
                            for r in permissions::pending(&manager.db).await.unwrap() {
                                manager
                                    .respond(&id, &r.request_id, Decision::Reject)
                                    .await
                                    .unwrap();
                                asked += 1;
                            }
                        }
                        "running" => {}
                        other => break assert_eq!(other, "idle"),
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            })
            .await
            .expect("turn did not finish");
            asked
        };
        let asked = turn("Remember the word walrus. Then run `mkdir refused_dir`.").await;
        assert!(asked >= 1);
        assert!(!dir.path().join("refused_dir").exists());

        manager.stop_all().await;
        turn("Which word did I ask you to remember? Reply with that word only.").await;
        let entries = transcript::load(&manager.db, &id).await.unwrap();
        let Some(Entry::Message { content, .. }) = entries.last() else {
            panic!("no reply: {entries:?}");
        };
        assert!(content.to_lowercase().contains("walrus"), "{content}");
        manager.stop_all().await;
    }

    #[tokio::test]
    async fn approve_all_answers_without_asking_and_records_it() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;
        manager
            .configure(&id, None, None, Some("all".into()))
            .await
            .unwrap();
        manager.send(&id, "ask").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        until(async || state(&manager, &id).await == "idle").await;
        let answer = std::fs::read_to_string(dir.path().join("answers.log")).unwrap();
        assert!(answer.contains(r#""behavior":"allow""#), "{answer}");
        let log = permissions::recent(&manager.db).await.unwrap();
        assert_eq!(log[0].decision.as_deref(), Some("allow_auto"));
        let bad = manager.configure(&id, None, None, Some("yolo".into()));
        assert!(bad.await.is_err());
        manager.stop_all().await;
    }

    #[tokio::test]
    async fn renaming_keeps_a_title_and_refuses_a_blank_one() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;
        sessions::rename(&manager.db, &id, "  New name ")
            .await
            .unwrap();
        assert!(sessions::rename(&manager.db, &id, "  ").await.is_err());
        assert!(sessions::rename(&manager.db, "nope", "x").await.is_err());
        let title = sessions::get(&manager.db, &id).await.unwrap().title;
        assert_eq!(title, "New name");
    }

    #[tokio::test]
    async fn an_account_runs_the_agent_from_its_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, first) = setup(dir.path()).await;
        std::fs::write(
            dir.path().join("fake.sh"),
            format!("echo \"$CLAUDE_CONFIG_DIR\" >> env.log\n{FAKE}"),
        )
        .unwrap();
        let folder = dir.path().join("work");
        let account = manager
            .add_account("claude", "Work", folder.to_str().unwrap())
            .await
            .unwrap();
        let project = projects::list(&manager.db).await.unwrap().remove(0);
        let session = manager
            .create(NewSession {
                project_id: project.id,
                agent: "claude".into(),
                title: String::new(),
                model: None,
                effort: None,
                account_id: Some(account.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap()
            .session;
        for id in [&session.id, &first] {
            manager.send(id, "hi").await.unwrap();
            until(async || state(&manager, id).await == "idle").await;
        }
        let env = std::fs::read_to_string(dir.path().join("env.log")).unwrap();
        let inherited = std::env::var("CLAUDE_CONFIG_DIR").unwrap_or_default();
        assert_eq!(
            env.lines().collect::<Vec<_>>(),
            [folder.to_str().unwrap(), &inherited]
        );
        assert!(accounts::remove(&manager.db, &account.id).await.is_err());
        manager.delete(&session.id).await.unwrap();
        accounts::remove(&manager.db, &account.id).await.unwrap();
        assert!(folder.is_dir());
        manager.stop_all().await;
    }

    #[tokio::test]
    async fn worktrees_and_attached_folders_keep_unsaved_work() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, _) = setup(dir.path()).await;
        let manager = manager.with_worktrees(dir.path().join("trees"));
        let git = |at: &std::path::Path, args: &[&str]| {
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(at)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .status()
                .unwrap();
            assert!(status.success(), "{args:?}");
        };
        let repo = dir.path().join("repo");
        let other = dir.path().join("other");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(repo.join("a.txt"), "one").unwrap();
        std::fs::write(repo.join(".env"), "SECRET=1").unwrap();
        git(&repo, &["init", "-q", "-b", "trunk"]);
        git(&repo, &["add", "a.txt"]);
        git(&repo, &["commit", "-qm", "first"]);
        let input = crate::projects::ProjectInput {
            name: "repo".into(),
            description: String::new(),
            path: repo.to_str().unwrap().into(),
            preferred_agent: None,
            preferred_model: None,
            account_id: None,
            instructions: String::new(),
        };
        let project = projects::create(&manager.db, input).await.unwrap();
        let new = |linked| NewSession {
            project_id: project.id.clone(),
            agent: "claude".into(),
            worktree: Some(Setup {
                copy: ".env*".into(),
                run: "touch ran".into(),
            }),
            linked,
            ..Default::default()
        };

        // A folder that cannot be attached leaves no session and no worktree behind.
        let missing = Linked {
            path: "/no/such/folder".into(),
            worktree: None,
        };
        assert!(manager.create(new(vec![missing])).await.is_err());
        assert_eq!(sessions::list(&manager.db).await.unwrap().len(), 1);

        let linked = Linked {
            path: other.to_str().unwrap().into(),
            worktree: None,
        };
        let made = manager.create(new(vec![linked])).await.unwrap();
        assert_eq!(made.warning, None);
        let tree = std::path::PathBuf::from(&made.session.cwd);
        assert!(tree.starts_with(dir.path().join("trees")));
        assert_eq!(
            std::fs::read_to_string(tree.join(".env")).unwrap(),
            "SECRET=1"
        );
        assert!(tree.join("a.txt").is_file() && tree.join("ran").is_file());

        let id = made.session.id;
        manager.send(&id, "hi").await.unwrap();
        until(async || state(&manager, &id).await == "idle").await;
        let args = std::fs::read_to_string(tree.join("args.log")).unwrap();
        let attached = other.canonicalize().unwrap();
        assert!(args.contains(&format!("--add-dir={}", attached.display())));

        // `ran` is untracked and not a copy, so it counts as work.
        assert!(manager.delete(&id).await.is_err());
        assert!(tree.is_dir());
        std::fs::remove_file(tree.join("ran")).unwrap();
        // The fake agent logs its arguments where it runs.
        std::fs::remove_file(tree.join("args.log")).unwrap();
        manager.delete(&id).await.unwrap();
        assert!(!tree.exists());
        assert!(other.is_dir() && repo.join(".env").is_file());
        manager.stop_all().await;
    }

    /// Spends real subscription quota: `cargo test live_claude -- --ignored`.
    #[tokio::test]
    #[ignore = "needs a signed-in Claude Code and uses quota"]
    async fn live_claude_stop_then_resume() {
        let dir = tempfile::tempdir().unwrap();
        let (_, _) = setup(dir.path()).await;
        let pool = db::open(&dir.path().join("antro.db")).await.unwrap();
        let project = projects::list(&pool).await.unwrap().remove(0);
        let manager = SessionManager::new(
            pool,
            EventBus::new(),
            vec![Arc::new(ClaudeCodeAdapter::default())],
        );
        let id = manager
            .create(NewSession {
                project_id: project.id,
                agent: "claude".into(),
                title: "live".into(),
                model: Some("haiku".into()),
                effort: None,
                account_id: None,
                ..Default::default()
            })
            .await
            .unwrap()
            .session
            .id;
        let mut events = manager.bus.subscribe();

        manager
            .send(
                &id,
                "Remember the word walrus. Then count from 1 to 400, one per line.",
            )
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(90), async {
            loop {
                if let Ok(AntroEvent::MessageDelta { .. }) = events.recv().await {
                    break;
                }
            }
        })
        .await
        .expect("no streamed text");
        manager.stop(&id).await.unwrap();
        assert_eq!(state(&manager, &id).await, "stopped");
        let native = sessions::get(&manager.db, &id)
            .await
            .unwrap()
            .native_session_id;
        assert!(native.is_some());

        manager
            .send(
                &id,
                "Which word did I ask you to remember? Reply with that word only.",
            )
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(90), async {
            while state(&manager, &id).await == "running" {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("no answer");
        assert_eq!(state(&manager, &id).await, "idle");
        let after = sessions::get(&manager.db, &id)
            .await
            .unwrap()
            .native_session_id;
        assert_eq!(after, native);
        let entries = transcript::load(&manager.db, &id).await.unwrap();
        let Some(Entry::Message { content, .. }) = entries.last() else {
            panic!("no reply: {entries:?}");
        };
        assert!(content.to_lowercase().contains("walrus"), "{content}");
        manager.stop_all().await;
    }

    /// Spends real subscription quota, like the test above.
    #[tokio::test]
    #[ignore = "needs a signed-in Claude Code and uses quota"]
    async fn live_claude_approvals() {
        let dir = tempfile::tempdir().unwrap();
        let (_, _) = setup(dir.path()).await;
        let pool = db::open(&dir.path().join("antro.db")).await.unwrap();
        let project = projects::list(&pool).await.unwrap().remove(0);
        let manager = SessionManager::new(
            pool,
            EventBus::new(),
            vec![Arc::new(ClaudeCodeAdapter::default())],
        );
        let id = manager
            .create(NewSession {
                project_id: project.id,
                agent: "claude".into(),
                title: "live".into(),
                model: Some("haiku".into()),
                effort: None,
                account_id: None,
                ..Default::default()
            })
            .await
            .unwrap()
            .session
            .id;

        // Runs one turn, answering every request the same way; returns how many came.
        let turn = async |text: &str, decision: Decision| {
            let mut asked = 0;
            manager.send(&id, text).await.unwrap();
            tokio::time::timeout(Duration::from_secs(120), async {
                loop {
                    match state(&manager, &id).await.as_str() {
                        "waiting_approval" => {
                            for r in permissions::pending(&manager.db).await.unwrap() {
                                manager.respond(&id, &r.request_id, decision).await.unwrap();
                                asked += 1;
                            }
                        }
                        "running" => {}
                        other => break assert_eq!(other, "idle"),
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            })
            .await
            .expect("turn did not finish");
            asked
        };

        let touch = "Run exactly this shell command with the Bash tool: touch allowed.txt";
        assert_eq!(turn(touch, Decision::AllowSession).await, 1);
        assert!(dir.path().join("allowed.txt").exists());
        std::fs::remove_file(dir.path().join("allowed.txt")).unwrap();
        assert_eq!(turn(touch, Decision::Reject).await, 0, "asked again");
        assert!(dir.path().join("allowed.txt").exists());

        let mkdir = "Run exactly this shell command with the Bash tool: mkdir refused_dir";
        assert!(turn(mkdir, Decision::Reject).await >= 1);
        assert!(!dir.path().join("refused_dir").exists());
        manager.stop_all().await;
    }

    #[tokio::test]
    async fn a_queued_message_waits_for_the_turn_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, id) = setup(dir.path()).await;
        let mut ready = manager.ready().unwrap();
        // Nothing running: it goes at once.
        manager.queue_message(&id, "one").await.unwrap();
        assert!(manager.queued(&id).await.unwrap().is_empty());
        until(async || state(&manager, &id).await == "idle").await;

        manager.send(&id, "hang").await.unwrap();
        manager.queue_message(&id, "two").await.unwrap();
        manager.queue_message(&id, "three").await.unwrap();
        let waiting = manager.queued(&id).await.unwrap();
        assert_eq!(waiting.len(), 2);
        manager.unqueue(&id, &waiting[1].id).await.unwrap();

        // A stopped turn keeps it; the next one that succeeds sends it.
        manager.stop(&id).await.unwrap();
        assert_eq!(manager.queued(&id).await.unwrap().len(), 1);
        manager.send(&id, "again").await.unwrap();
        assert_eq!(ready.recv().await.unwrap(), id);
        manager.send_queued(&id).await.unwrap();
        assert!(manager.queued(&id).await.unwrap().is_empty());
        until(async || state(&manager, &id).await == "idle").await;
        let said = transcript::load(&manager.db, &id).await.unwrap();
        assert!(format!("{said:?}").contains("two"));
        manager.stop_all().await;
    }
}
