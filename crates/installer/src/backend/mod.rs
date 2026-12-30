//! Reading and changing the system's cursors. [`System`] is the one for the system the app is
//! built for; both versions have the same methods.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::System;
#[cfg(windows)]
pub use windows::System;

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("the installer only supports Windows and Linux");

/// The cursor files, packed into the app by build.rs.
mod payload {
    #[cfg(windows)]
    use pibby_core::pointers::Role;
    include!(concat!(env!("OUT_DIR"), "/payload.rs"));
}

/// Everything the window shows about the system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub installed: bool,
    pub backup: Option<BackupInfo>,
    pub detection: Detection,
    /// The current cursors are something the user would miss: neither standard ones nor ours.
    pub has_custom: bool,
}

/// Which cursor set is in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detection {
    pub name: String,
    pub kind: Kind,
    pub summary: String,
    /// The folder the cursors are in, if they are not the standard ones.
    pub source: Option<PathBuf>,
    pub pointers: Vec<Pointer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Ours
    Pibby,
    /// Some pointers are ours (Windows only)
    Mixed,
    Custom,
    /// Recoloured or resized by the Windows accessibility settings
    Accessibility,
    /// Comes with the system
    Standard,
    /// The selected theme isn't there (Linux only)
    Missing,
}

/// One row of the Details window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub label: &'static str,
    pub origin: String,
    /// Path of the file, without the folder that is shown above the list.
    pub file: String,
    pub exists: bool,
}

/// The part of a backup that is shown in the window.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BackupInfo {
    pub name: String,
    pub created: String,
}

const BACKUP_FILE: &str = "backup.json";

/// The saved backup's details, or `None` if there is no backup or its file is damaged.
fn read_backup_info(backup_dir: &Path) -> Option<BackupInfo> {
    serde_json::from_slice(&fs::read(backup_dir.join(BACKUP_FILE)).ok()?).ok()
}

/// Reads the whole backup, to restore it.
fn read_backup<T: for<'de> Deserialize<'de>>(backup_dir: &Path) -> Result<T> {
    let data = fs::read(backup_dir.join(BACKUP_FILE)).context("No backup found.")?;
    serde_json::from_slice(&data).context("The backup is damaged.")
}

/// Writes a new backup next to the old one and only then swaps them, so a failure at any point
/// (disk full, unreadable cursor file, ...) leaves the old backup as it was.
fn replace_backup(backup_dir: &Path, fill: impl FnOnce(&Path) -> Result<serde_json::Value>) -> Result<()> {
    let (new, old) = (backup_dir.with_extension("new"), backup_dir.with_extension("old"));
    remove_dir(&new)?;
    fs::create_dir_all(&new).with_context(|| format!("Can't create {}", new.display()))?;
    let done = write_backup(&new, fill).and_then(|()| swap_in(&new, backup_dir, &old));
    if done.is_err() {
        let _ = remove_dir(&new); // the error that matters is the first one
    }
    done
}

fn write_backup(folder: &Path, fill: impl FnOnce(&Path) -> Result<serde_json::Value>) -> Result<()> {
    let info = serde_json::to_vec_pretty(&fill(folder)?)?;
    fs::write(folder.join(BACKUP_FILE), info).context("Can't write the backup")
}

/// Puts the folder `new` in the place of `current`. Renaming works completely or not at all,
/// unlike deleting, which can stop halfway through a folder.
fn swap_in(new: &Path, current: &Path, old: &Path) -> Result<()> {
    remove_dir(old)?;
    let replaces = current.exists();
    if replaces {
        fs::rename(current, old).context("Can't replace the old backup")?;
    }
    if let Err(e) = fs::rename(new, current) {
        if replaces {
            let _ = fs::rename(old, current);
        }
        return Err(e).context("Can't put the new backup in place");
    }
    let _ = remove_dir(old); // the new backup is in place, so leftovers do no harm
    Ok(())
}

/// Deletes a folder. It's fine if there is none.
fn remove_dir(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("Can't delete {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// The current local time, as shown for backups.
fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

/// A folder from an environment variable, if it is set to something.
fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn env_is_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty())
}

/// The app's own settings, one small JSON file.
#[derive(Clone, Debug)]
pub struct Settings {
    file: PathBuf,
}

impl Settings {
    const GLITCH: &str = "glitch_windows";

    pub fn new(data_dir: &Path) -> Self {
        Self { file: data_dir.join("settings.json") }
    }

    fn load(&self) -> serde_json::Map<String, serde_json::Value> {
        fs::read(&self.file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    pub fn glitch_windows(&self) -> bool {
        self.load().get(Self::GLITCH).and_then(serde_json::Value::as_bool).unwrap_or(false)
    }

    /// Remembers the choice. If it can't be saved, the box still works until the app is closed.
    pub fn set_glitch_windows(&self, on: bool) {
        let mut all = self.load();
        all.insert(Self::GLITCH.into(), on.into());
        if let (Some(folder), Ok(text)) = (self.file.parent(), serde_json::to_vec_pretty(&all)) {
            let _ = fs::create_dir_all(folder).and_then(|()| fs::write(&self.file, text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_backup_keeps_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let backup = dir.path().join("backup");
        let info = |name: &str| serde_json::json!({"name": name, "created": "today"});
        replace_backup(&backup, |_| Ok(info("first"))).unwrap();
        replace_backup(&backup, |_| anyhow::bail!("disk full")).unwrap_err();
        assert_eq!(read_backup_info(&backup).unwrap().name, "first");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "the unfinished backup is still there");
        replace_backup(&backup, |_| Ok(info("second"))).unwrap();
        assert_eq!(read_backup_info(&backup).unwrap().name, "second");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nothing left lying around");
    }

    #[test]
    fn damaged_files_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        for text in ["", "{", "[]", "null", r#"{"name": 3, "created": "x"}"#, r#"{"name": "x"}"#] {
            fs::write(dir.path().join(BACKUP_FILE), text).unwrap();
            assert_eq!(read_backup_info(dir.path()), None, "{text}");
        }
        let settings = Settings::new(dir.path());
        for text in ["", "[1]", r#"{"glitch_windows": "yes"}"#] {
            fs::write(&settings.file, text).unwrap();
            assert!(!settings.glitch_windows(), "{text}");
        }
    }

    #[test]
    fn settings_are_saved_and_other_ones_kept() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings::new(&dir.path().join("not/there/yet"));
        assert!(!settings.glitch_windows());
        settings.set_glitch_windows(true);
        assert!(settings.glitch_windows());
        fs::write(&settings.file, r#"{"other": 1, "glitch_windows": true}"#).unwrap();
        settings.set_glitch_windows(false);
        assert_eq!(settings.load().get("other").unwrap(), 1);
        assert!(!settings.glitch_windows());
    }
}
