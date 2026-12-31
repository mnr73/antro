//! Everything the UI can ask of the core, by name. Results and arguments are JSON so the same
//! calls work across the core's socket.

use std::path::PathBuf;

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use crate::{
    accounts,
    adapters::{Capabilities, Detection},
    error::{Error, Result},
    events::{AntroEvent, EventBus, LogLevel},
    manager::SessionManager,
    permissions,
    projects::{self, ProjectInput},
    repo, session_repos,
    sessions::{self, NewSession},
    settings, skills, usage, workspace,
};

pub struct Core {
    pub db: sqlx::SqlitePool,
    pub bus: EventBus,
    pub sessions: SessionManager,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentInfo {
    id: &'static str,
    display_name: &'static str,
    capabilities: Capabilities,
    detection: Detection,
}

fn arg<T: DeserializeOwned>(params: &Value, name: &str) -> Result<T> {
    serde_json::from_value(params[name].clone())
        .map_err(|e| Error::Invalid(format!("bad argument `{name}`: {e}")))
}

fn json(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| Error::Invalid(format!("unserializable result: {e}")))
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| Error::Invalid(format!("background task failed: {e}")))
}

impl Core {
    async fn skill_folders(&self) -> Result<Vec<String>> {
        let value = settings::get(&self.db, skills::FOLDERS).await?;
        Ok(value
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default())
    }

    async fn trace(&self, session_id: &str) -> Result<workspace::Trace> {
        let session = sessions::get(&self.db, session_id).await?;
        let calls: Vec<(String, String)> =
            sqlx::query_as("SELECT name, input FROM tool_calls WHERE session_id = ?1")
                .bind(session_id.to_owned())
                .fetch_all(&self.db)
                .await?;
        let folders = session_repos::list(&self.db, session_id).await?;
        let (mut linked, mut worktrees) = (Vec::new(), Vec::new());
        for folder in &folders {
            if folder.worktree_path.is_some() {
                worktrees.push(folder.dir());
            } else if folder.role == "linked" {
                linked.push(folder.dir());
            }
        }
        Ok(workspace::Trace {
            linked,
            worktrees,
            cwd: session.cwd.into(),
            started: session.created_at,
            tools: calls
                .into_iter()
                .map(|(name, input)| (name, serde_json::from_str(&input).unwrap_or_default()))
                .collect(),
        })
    }

    pub async fn call(&self, method: &str, params: &Value) -> Result<Value> {
        let id = || arg::<String>(params, "id");
        let session = || arg::<String>(params, "sessionId");
        match method {
            "list_projects" => json(projects::list(&self.db).await?),
            "create_project" => {
                let input: ProjectInput = arg(params, "input")?;
                json(projects::create(&self.db, input).await?)
            }
            "update_project" => {
                let input: ProjectInput = arg(params, "input")?;
                json(projects::update(&self.db, &id()?, input).await?)
            }
            "delete_project" => {
                let id = id()?;
                for session in sessions::list(&self.db).await? {
                    if session.project_id == id {
                        self.sessions.delete(&session.id).await?;
                    }
                }
                json(projects::delete(&self.db, &id).await?)
            }
            "browse_dirs" => {
                let path: Option<String> = arg(params, "path")?;
                json(blocking(move || workspace::browse(path.as_deref())).await??)
            }
            "inspect_path" => {
                let path: PathBuf = arg(params, "path")?;
                json(blocking(move || repo::inspect(&path)).await?)
            }
            "list_sessions" => json(sessions::list(&self.db).await?),
            "list_agents" => {
                let adapters = self.sessions.adapters().to_vec();
                json(
                    blocking(move || {
                        adapters
                            .iter()
                            .map(|a| AgentInfo {
                                id: a.id(),
                                display_name: a.display_name(),
                                capabilities: a.capabilities(),
                                detection: a.detect(),
                            })
                            .collect::<Vec<_>>()
                    })
                    .await?,
                )
            }
            "create_session" => {
                let input: NewSession = arg(params, "input")?;
                json(self.sessions.create(input).await?)
            }
            "session_folders" => json(session_repos::list(&self.db, &session()?).await?),
            "attach_folder" => {
                let folder: session_repos::Linked = arg(params, "folder")?;
                json(self.sessions.attach(&session()?, &folder).await?)
            }
            "detach_folder" => {
                let path: String = arg(params, "path")?;
                json(self.sessions.detach(&session()?, &path).await?)
            }
            "session_totals" => json(usage::session(&self.db, &session()?).await?),
            "session_details" => json(self.sessions.details(&session()?).await?),
            "terminal_sessions" => json(self.sessions.terminal_sessions().await?),
            "import_session" => {
                let agent: String = arg(params, "agent")?;
                let native: String = arg(params, "nativeId")?;
                json(self.sessions.import(&agent, &native).await?)
            }
            "configure_session" => {
                let model: Option<String> = arg(params, "model")?;
                let effort: Option<String> = arg(params, "effort")?;
                let approval: Option<String> = arg(params, "approval")?;
                json(
                    self.sessions
                        .configure(&session()?, model, effort, approval)
                        .await?,
                )
            }
            "rename_session" => {
                let title: String = arg(params, "title")?;
                json(sessions::rename(&self.db, &session()?, &title).await?)
            }
            "send_message" => {
                let text: String = arg(params, "text")?;
                json(self.sessions.send(&session()?, &text).await?)
            }
            "queue_message" => {
                let text: String = arg(params, "text")?;
                json(self.sessions.queue_message(&session()?, &text).await?)
            }
            "queued_messages" => json(self.sessions.queued(&session()?).await?),
            "unqueue_message" => json(self.sessions.unqueue(&session()?, &id()?).await?),
            "steer_message" => {
                let text: String = arg(params, "text")?;
                json(self.sessions.steer(&session()?, &text).await?)
            }
            "stop_session" => json(self.sessions.stop(&session()?).await?),
            "delete_session" => json(self.sessions.delete(&session()?).await?),
            "get_transcript" => json(self.sessions.transcript(&session()?).await?),
            "respond_permission" => {
                let request: String = arg(params, "requestId")?;
                let decision = arg(params, "decision")?;
                json(
                    self.sessions
                        .respond(&session()?, &request, decision)
                        .await?,
                )
            }
            "pending_permissions" => json(permissions::pending(&self.db).await?),
            "permission_log" => json(permissions::recent(&self.db).await?),
            "list_accounts" => json(accounts::list(&self.db).await?),
            "add_account" => {
                let agent: String = arg(params, "agent")?;
                let name: String = arg(params, "name")?;
                let folder: String = arg(params, "configDir")?;
                json(self.sessions.add_account(&agent, &name, &folder).await?)
            }
            "remove_account" => json(accounts::remove(&self.db, &id()?).await?),
            "account_signed_in" => {
                let account = accounts::get(&self.db, &id()?).await?;
                let adapter = self
                    .sessions
                    .adapter_for(&account.agent, Some(&account.id))
                    .await?;
                json(blocking(move || adapter.detect().signed_in).await?)
            }
            "agent_account" => {
                let agent: String = arg(params, "agent")?;
                let account: Option<String> = arg(params, "accountId")?;
                let adapter = self
                    .sessions
                    .adapter_for(&agent, account.as_deref())
                    .await?;
                let report = blocking(move || adapter.account())
                    .await?
                    .ok_or_else(|| Error::Invalid("this agent has no account report".into()))?
                    .map_err(Error::Invalid)?;
                json(report)
            }
            "agent_usage" => {
                let agent: String = arg(params, "agent")?;
                let account: Option<String> = arg(params, "accountId")?;
                json(usage::summary(&self.db, &agent, account.as_deref()).await?)
            }
            "session_repos" => {
                let trace = self.trace(&session()?).await?;
                json(blocking(move || workspace::repos(&trace)).await?)
            }
            "file_diff" => {
                let trace = self.trace(&session()?).await?;
                let root: PathBuf = arg(params, "root")?;
                let path: String = arg(params, "path")?;
                let staged: bool = arg(params, "staged")?;
                json(blocking(move || workspace::diff(&trace, &root, &path, staged)).await??)
            }
            "git_action" => {
                let trace = self.trace(&session()?).await?;
                let root: PathBuf = arg(params, "root")?;
                let action: workspace::Action = arg(params, "action")?;
                json(workspace::run(&trace, &root, &action).await?)
            }
            "repo_commits" => {
                let trace = self.trace(&session()?).await?;
                let root: PathBuf = arg(params, "root")?;
                let limit: usize = arg(params, "limit")?;
                json(blocking(move || workspace::commits(&trace, &root, limit)).await??)
            }
            "commit_diff" => {
                let trace = self.trace(&session()?).await?;
                let root: PathBuf = arg(params, "root")?;
                let hash: String = arg(params, "hash")?;
                json(blocking(move || workspace::commit_diff(&trace, &root, &hash)).await??)
            }
            "file_roots" => {
                let trace = self.trace(&session()?).await?;
                json(blocking(move || workspace::roots(&trace)).await?)
            }
            "list_dir" => {
                let trace = self.trace(&session()?).await?;
                let root: PathBuf = arg(params, "root")?;
                let path: String = arg(params, "path")?;
                json(blocking(move || workspace::list_dir(&trace, &root, &path)).await??)
            }
            "search_files" => {
                let trace = self.trace(&session()?).await?;
                let query: String = arg(params, "query")?;
                json(blocking(move || workspace::search(&trace, &query)).await?)
            }
            "read_file" => {
                let trace = self.trace(&session()?).await?;
                let root: PathBuf = arg(params, "root")?;
                let path: String = arg(params, "path")?;
                json(blocking(move || workspace::read_file(&trace, &root, &path)).await??)
            }
            "list_skills" => {
                let folders = self.skill_folders().await?;
                json(blocking(move || skills::list(&folders)).await?)
            }
            "session_skills" => {
                let id = session()?;
                let folders = self.skill_folders().await?;
                let cwd = PathBuf::from(sessions::get(&self.db, &id).await?.cwd);
                let rows: Vec<(String, String, String)> = sqlx::query_as(
                    "SELECT id, name, input FROM tool_calls
                     WHERE session_id = ?1 AND status = 'ok' ORDER BY seq",
                )
                .bind(id)
                .fetch_all(&self.db)
                .await?;
                let calls: Vec<skills::Call> = rows
                    .into_iter()
                    .map(|(id, name, input)| skills::Call {
                        id,
                        name,
                        input: serde_json::from_str(&input).unwrap_or_default(),
                    })
                    .collect();
                json(
                    blocking(move || skills::activity(&calls, &cwd, &skills::list(&folders)))
                        .await?,
                )
            }
            "get_setting" => {
                let key: String = arg(params, "key")?;
                json(settings::get(&self.db, &key).await?)
            }
            "set_setting" => {
                let key: String = arg(params, "key")?;
                let value: String = arg(params, "value")?;
                json(settings::set(&self.db, &key, &value).await?)
            }
            // Lets Settings verify the core → UI event path.
            "emit_test_event" => {
                self.bus.publish(AntroEvent::Log {
                    session_id: None,
                    level: LogLevel::Info,
                    source: "settings".into(),
                    message: arg(params, "message")?,
                });
                Ok(Value::Null)
            }
            other => Err(Error::Invalid(format!("the core has no `{other}` call"))),
        }
    }
}
