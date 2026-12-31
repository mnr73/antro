//! The core runs as its own process (ADR 0006): it owns the database and the agent processes,
//! and the window is one client of it. Closing or rebuilding the window leaves agents working.
//!
//! The wire is JSON lines over a Unix socket in the data folder:
//! `{id, method, params}` → `{id, ok}` | `{id, err}`, plus `{event}` pushed at any time.

mod api;
mod client;
mod remote;
mod server;

use std::path::{Path, PathBuf};

pub use api::Core;
pub use client::{Client, Notice};
pub use remote::Remote;
pub use server::{bridge, launch, run, run_server};

fn socket(data_dir: &Path) -> PathBuf {
    data_dir.join("core.sock")
}

/// When this binary was built, as far as the file system knows. Newer replaces older.
pub(crate) fn build_of(exe: &Path) -> u64 {
    std::fs::metadata(exe)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use serde_json::json;

    use super::*;

    fn client(dir: &Path, build: u64) -> (Client, mpsc::Receiver<Notice>) {
        let (tx, rx) = mpsc::channel();
        let client = Client::start(dir.to_owned(), None, build, move |n| {
            let _ = tx.send(n);
        });
        (client, rx)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn serves_calls_and_events_and_retires_for_a_newer_build() {
        let dir = tempfile::tempdir().unwrap();
        let server = tokio::spawn(server::serve(dir.path().to_owned(), 10, Duration::MAX));
        let (old, notices) = client(dir.path(), 10);

        assert_eq!(
            old.call("list_projects", json!({})).await.unwrap(),
            json!([])
        );
        old.call("emit_test_event", json!({ "message": "hi" }))
            .await
            .unwrap();
        let event = loop {
            match notices.recv_timeout(Duration::from_secs(5)).unwrap() {
                Notice::Event(event) => break event,
                Notice::Connected { .. } => {}
            }
        };
        assert_eq!(event["message"], "hi");
        let err = old.call("nope", json!({})).await.unwrap_err();
        assert_eq!(err["kind"], "invalid");

        // A second core for the same folder bows out.
        server::serve(dir.path().to_owned(), 10, Duration::MAX)
            .await
            .unwrap();
        assert!(!server.is_finished());

        let _newer = client(dir.path(), 11);
        tokio::time::timeout(Duration::from_secs(10), server)
            .await
            .expect("the idle core should retire")
            .unwrap()
            .unwrap();
    }

    /// Needs the server of `scripts/server/test/up.sh`:
    /// `ANTRO_SSH="ssh -F <work>/config" cargo test live_remote -- --ignored`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs the Docker test server"]
    async fn live_remote_agent_keeps_working_with_no_window() {
        let remote = Remote::new("antro-test").unwrap();
        remote.check().await.unwrap();
        let connect = || {
            let (tx, rx) = mpsc::channel();
            let client = Client::remote(remote.clone(), move |n| {
                let _ = tx.send(n);
            });
            (client, rx)
        };

        let (client, _events) = connect();
        let home = client
            .call("browse_dirs", json!({ "path": null }))
            .await
            .unwrap();
        assert!(home["dirs"].as_array().unwrap().contains(&json!("demo")));
        let path = format!("{}/demo", home["path"].as_str().unwrap());
        let projects = client.call("list_projects", json!({})).await.unwrap();
        let project = match projects
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["path"] == path)
        {
            Some(found) => found.clone(),
            None => {
                let input = json!({ "input": { "name": "demo", "description": "", "path": path,
                    "preferredAgent": null, "preferredModel": null, "instructions": "" } });
                client.call("create_project", input).await.unwrap()
            }
        };
        let input = json!({ "input": { "projectId": project["id"], "agent": "claude",
            "title": "remote", "model": null } });
        let session = client.call("create_session", input).await.unwrap();
        let id = session["id"].clone();
        client
            .call("send_message", json!({ "sessionId": id, "text": "hello" }))
            .await
            .unwrap();

        // Close the window while the agent is still working.
        client.stop();
        drop(client);
        tokio::time::sleep(Duration::from_secs(14)).await;

        let (client, _events) = connect();
        let sessions = client.call("list_sessions", json!({})).await.unwrap();
        let found = sessions
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap();
        assert_eq!(found["state"], "idle");
        let transcript = client
            .call("get_transcript", json!({ "sessionId": id }))
            .await
            .unwrap();
        assert!(transcript.to_string().contains("Done on "), "{transcript}");
        let files = client
            .call(
                "list_dir",
                json!({ "sessionId": id, "root": path, "path": "" }),
            )
            .await
            .unwrap();
        assert!(files.to_string().contains("fake-agent-finished.txt"));
        client
            .call("delete_session", json!({ "sessionId": id }))
            .await
            .unwrap();
        client.stop();
    }
}
