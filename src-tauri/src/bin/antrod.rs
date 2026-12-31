//! Antro's core without a window, for a server. `antrod --core <dir>` serves, `antrod bridge`
//! is what a window runs over SSH.

use std::{path::PathBuf, process::ExitCode};

use antro_lib::core;

fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("antrod"))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().unwrap_or_default();
    let dir = args.next().map(PathBuf::from).or_else(data_dir);
    let dir = dir.ok_or("set HOME, or give the data folder")?;
    match mode.to_str() {
        Some("--core" | "serve") => core::run_server(dir),
        Some("--launch-core") => Ok(core::launch(&std::env::current_exe()?, &dir)?),
        Some("bridge") => Ok(core::bridge(&std::env::current_exe()?, &dir)?),
        Some("version") => {
            println!("antrod {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => Err("usage: antrod serve|bridge|version [data folder]".into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("antrod: {err}");
            ExitCode::FAILURE
        }
    }
}
