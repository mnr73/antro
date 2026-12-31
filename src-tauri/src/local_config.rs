//! Settings of this window kept as plain files, so a person (or an agent they ask) can change
//! them: appearance, sounds, and the skills that describe how. Nothing here affects what an
//! agent is allowed to do.

use std::path::{Path, PathBuf};

use serde_json::Value;

const KINDS: [&str; 4] = ["done", "approval", "question", "error"];
const FORMATS: [&str; 5] = ["wav", "mp3", "ogg", "flac", "m4a"];
/// Sounds are short; anything larger is a mistake.
const MAX_SOUND: u64 = 5 * 1024 * 1024;
const PREFERENCES: &str = "preferences.json";

/// Shipped inside the program, so they always describe this version.
const SKILLS: [(&str, &str); 2] = [
    (
        "antro-settings",
        include_str!("../../skills/antro-settings/SKILL.md"),
    ),
    (
        "antro-server",
        include_str!("../../skills/antro-server/SKILL.md"),
    ),
];

pub fn skills_dir(dir: &Path) -> PathBuf {
    dir.join("skills")
}

pub fn write_skills(dir: &Path) -> std::io::Result<()> {
    for (name, text) in SKILLS {
        let folder = skills_dir(dir).join(name);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("SKILL.md"), text)?;
    }
    Ok(())
}

/// `None` until something was written. A broken file is an error, so it is not overwritten.
pub fn preferences(dir: &Path) -> Result<Option<Value>, String> {
    match std::fs::read(dir.join(PREFERENCES)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{PREFERENCES}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{PREFERENCES}: {e}")),
    }
}

pub fn set_preferences(dir: &Path, preferences: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(preferences).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(dir.join(PREFERENCES), text + "\n"))
        .map_err(|e| format!("{PREFERENCES}: {e}"))
}

/// The file that replaces the built-in sound of `kind`.
fn sound_file(dir: &Path, kind: &str) -> Option<PathBuf> {
    FORMATS
        .iter()
        .map(|ext| dir.join("sounds").join(format!("{kind}.{ext}")))
        .find(|path| path.is_file())
}

/// `(kind, file name)` of every replaced sound.
pub fn sounds(dir: &Path) -> Vec<(&'static str, String)> {
    KINDS
        .iter()
        .filter_map(|kind| {
            let path = sound_file(dir, kind)?;
            Some((*kind, path.file_name()?.to_string_lossy().into_owned()))
        })
        .collect()
}

/// Empty when the built-in sound is in use.
pub fn sound(dir: &Path, kind: &str) -> Result<Vec<u8>, String> {
    let Some(path) = KINDS
        .contains(&kind)
        .then(|| sound_file(dir, kind))
        .flatten()
    else {
        return Ok(Vec::new());
    };
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_SOUND {
        return Err(format!("{} is too large for a sound", path.display()));
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

pub fn remove_sound(dir: &Path, kind: &str) -> Result<(), String> {
    if !KINDS.contains(&kind) {
        return Err(format!("there is no sound called {kind}"));
    }
    while let Some(path) = sound_file(dir, kind) {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn set_sound(dir: &Path, kind: &str, format: &str, data: &[u8]) -> Result<(), String> {
    let format = format.to_ascii_lowercase();
    if !FORMATS.contains(&format.as_str()) || data.len() as u64 > MAX_SOUND {
        return Err("choose a WAV, MP3, OGG, FLAC or M4A file under 5 MB".into());
    }
    remove_sound(dir, kind)?;
    let folder = dir.join("sounds");
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(folder.join(format!("{kind}.{format}")), data))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_file_replaces_the_built_in_one() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        assert!(sound(dir, "done").unwrap().is_empty());
        set_sound(dir, "done", "WAV", b"one").unwrap();
        set_sound(dir, "done", "mp3", b"two").unwrap();
        assert_eq!(sounds(dir), [("done", "done.mp3".to_owned())]);
        assert_eq!(sound(dir, "done").unwrap(), b"two");
        remove_sound(dir, "done").unwrap();
        assert!(sounds(dir).is_empty());
        assert!(set_sound(dir, "../x", "wav", b"").is_err());
    }

    #[test]
    fn a_broken_preferences_file_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(preferences(dir.path()).unwrap(), None);
        std::fs::write(dir.path().join(PREFERENCES), "{").unwrap();
        assert!(preferences(dir.path()).is_err());
    }
}
