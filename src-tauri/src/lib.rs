pub mod accounts;
pub mod adapters;
pub mod appimage;
pub mod core;
pub mod db;
pub mod error;
pub mod events;
#[cfg(feature = "desktop")]
mod local_config;
pub mod manager;
pub mod permissions;
pub mod projects;
pub mod queue;
pub mod repo;
#[cfg(feature = "desktop")]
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

#[cfg(feature = "desktop")]
mod window;
#[cfg(feature = "desktop")]
pub use window::run;
