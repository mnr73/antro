//! An AppImage's launcher points `PATH`, `LD_LIBRARY_PATH`, `PYTHONHOME` and others into its own
//! bundle. Programs of the machine (agents and their commands, ssh) must not inherit that.

use std::{ffi::OsString, path::Path};

/// Set by the launcher without naming the bundle.
const ALWAYS: [&str; 6] = [
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "GTK_THEME",
    "PYTHONDONTWRITEBYTECODE",
];

/// What to change so that `vars` are the machine's own again: a new value, or `None` to remove.
/// Nothing outside an AppImage.
pub fn host_changes(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    let vars: Vec<_> = vars.into_iter().collect();
    let Some(appdir) = vars
        .iter()
        .find(|(name, _)| name == "APPDIR")
        .map(|(_, dir)| dir.clone())
        .filter(|dir| !dir.is_empty())
    else {
        return Vec::new();
    };
    vars.into_iter()
        .filter_map(|(name, value)| {
            if ALWAYS.iter().any(|v| name == *v) {
                return Some((name, None));
            }
            let parts: Vec<_> = std::env::split_paths(&value).collect();
            if !parts.iter().any(|p| p.starts_with(Path::new(&appdir))) {
                return None;
            }
            let kept: Vec<_> = parts
                .into_iter()
                .filter(|p| !p.as_os_str().is_empty() && !p.starts_with(&appdir))
                .collect();
            let kept = std::env::join_paths(kept).ok().filter(|v| !v.is_empty());
            Some((name, kept))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(list: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        list.iter().map(|(k, v)| (k.into(), v.into())).collect()
    }

    #[test]
    fn only_the_bundles_entries_are_taken_out() {
        let changes = host_changes(vars(&[
            ("APPDIR", "/tmp/.mount_a"),
            ("PATH", "/tmp/.mount_a/usr/bin/:/usr/bin"),
            ("PYTHONHOME", "/tmp/.mount_a/usr/"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_a//usr/lib/:"),
            ("HOME", "/home/x"),
        ]));
        let get = |name: &str| changes.iter().find(|(k, _)| k == name).map(|c| c.1.clone());
        assert_eq!(get("PATH"), Some(Some("/usr/bin".into())));
        assert_eq!(get("PYTHONHOME"), Some(None));
        assert_eq!(get("LD_LIBRARY_PATH"), Some(None));
        assert_eq!(get("APPDIR"), Some(None));
        assert_eq!(get("HOME"), None);
    }

    #[test]
    fn nothing_changes_outside_an_appimage() {
        assert!(host_changes(vars(&[("PATH", "/usr/bin")])).is_empty());
    }
}
