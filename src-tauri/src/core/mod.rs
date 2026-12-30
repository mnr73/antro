//! The core runs as its own process (ADR 0006): it owns the database and the agent processes,
//! and the window is one client of it. Closing or rebuilding the window leaves agents working.
//!
//! The wire is JSON lines over a Unix socket in the data folder:
//! `{id, method, params}` → `{id, ok}` | `{id, err}`, plus `{event}` pushed at any time.

mod api;
mod client;
mod server;

use std::path::{Path, PathBuf};

pub use api::Core;
pub use client::{Client, Notice};
pub use server::{launch, run};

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
}
