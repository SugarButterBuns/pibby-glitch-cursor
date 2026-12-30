//! Installs, backs up, uninstalls and restores for real, but in a temporary folder and with a
//! registry key of its own. The user's cursors are never touched.
#![cfg(windows)]
// `clippy.toml` allows `unwrap` inside #[test] functions; this is for the helpers around them
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use pibby_core::pointers::Role;
use pibby_installer::backend::{Kind, System};
use tempfile::TempDir;
use windows_registry::{CURRENT_USER, Key, Type};

struct Pc {
    folder: TempDir,
    key: String,
    system: System,
}

impl Pc {
    fn new(test: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let key = format!(r"Software\PibbyGlitchCursorTest-{}-{test}", std::process::id());
        CURRENT_USER.create(&key).unwrap();
        Self { system: System::for_test(folder.path(), &key), folder, key }
    }

    fn registry(&self) -> Key {
        CURRENT_USER.options().read().write().open(&self.key).unwrap()
    }

    fn get(&self, name: &str) -> String {
        self.registry().get_string(name).unwrap()
    }

    fn set(&self, name: &str, value: &str) {
        self.registry().set_expand_string(name, value).unwrap();
    }

    /// All values, to compare before and after.
    fn everything(&self) -> Vec<(String, Type, Vec<u8>)> {
        let mut all: Vec<_> = self.registry().values().unwrap().map(|(name, v)| (name, v.ty(), v.to_vec())).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    }

    /// Selects a made-up cursor pack for every pointer.
    fn use_pack(&self, name: &str) -> PathBuf {
        let pack = self.folder.path().join(name).join("Cursors");
        fs::create_dir_all(&pack).unwrap();
        let files = Role::ALL.map(|role| {
            let file = pack.join(format!("{}.cur", role.name()));
            fs::write(&file, role.name()).unwrap();
            self.set(role.name(), file.to_str().unwrap());
            file.to_str().unwrap().to_owned()
        });
        self.registry().set_string("", name).unwrap();
        self.registry().set_u32("Scheme Source", 1).unwrap();
        let schemes = CURRENT_USER.create(format!(r"{}\Schemes", self.key)).unwrap();
        schemes.set_expand_string(name, files.join(",")).unwrap();
        pack
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.key);
    }
}

#[test]
fn a_custom_pack_survives_install_and_restore() {
    let pc = Pc::new("pack");
    let pack = pc.use_pack("Neon Pack");
    let before = pc.everything();

    let first = pc.system.snapshot().unwrap();
    assert_eq!((first.detection.kind, first.detection.name.as_str()), (Kind::Custom, "Neon Pack"));
    assert_eq!(first.detection.summary, "Custom set, 17/17 pointers from \"Neon Pack\"");
    assert_eq!(first.detection.source.as_deref(), Some(pack.as_path()));
    assert_eq!(first.detection.pointers[0].file, "Arrow.cur");
    assert!(first.has_custom && !first.installed && first.backup.is_none());

    pc.system.backup().unwrap();
    pc.system.install().unwrap();
    let installed = pc.system.snapshot().unwrap();
    assert!(installed.installed && !installed.has_custom);
    assert_eq!(installed.detection.kind, Kind::Pibby);
    assert_eq!(installed.detection.summary, "All 17 pointers installed");
    assert_eq!(installed.backup.unwrap().name, "Neon Pack");
    let hand = fs::read(pc.get("Hand")).unwrap();
    assert_eq!(hand, pibby_core::windows::ani_file(Role::Hand));

    // The pack gets deleted, and still comes back
    fs::remove_dir_all(pack.parent().unwrap()).unwrap();
    pc.system.uninstall().unwrap();
    assert_eq!(pc.system.snapshot().unwrap().detection.kind, Kind::Standard);
    assert!(!pc.folder.path().join(r"Cursors\PibbyGlitchCursor").exists());
    pc.system.restore().unwrap();
    assert_eq!(pc.everything(), before);
    assert_eq!(fs::read_to_string(pack.join("Hand.cur")).unwrap(), "Hand");
    assert_eq!(pc.system.snapshot().unwrap().detection, first.detection);
}

#[test]
fn restore_uses_the_backup_copy_where_it_cannot_write() {
    let pc = Pc::new("redirect");
    let pack = pc.use_pack("Gone");
    pc.system.backup().unwrap();
    fs::remove_dir_all(pack.parent().unwrap()).unwrap();
    fs::write(pack.parent().unwrap(), "a file is in the way of the folder").unwrap();
    pc.system.restore().unwrap();
    let arrow = pc.get("Arrow");
    assert!(arrow.contains(r"PibbyGlitchCursor\backup\files"), "{arrow}");
    assert_eq!(fs::read_to_string(arrow).unwrap(), "Arrow");
    let schemes = CURRENT_USER.open(format!(r"{}\Schemes", pc.key)).unwrap();
    assert!(!schemes.get_string("Gone").unwrap().contains(r"Gone\Cursors"));

    // Backing up again reads from the old backup, which must not be deleted too early
    pc.system.backup().unwrap();
    let files = pc.folder.path().join(r"PibbyGlitchCursor\backup\files");
    assert_eq!(fs::read_dir(files).unwrap().count(), 17);
}

#[test]
fn restore_without_or_with_a_damaged_backup_changes_nothing() {
    let pc = Pc::new("damaged");
    pc.use_pack("Mine");
    let before = pc.everything();
    assert_eq!(pc.system.restore().unwrap_err().to_string(), "No backup found.");
    let folder = pc.folder.path().join(r"PibbyGlitchCursor\backup");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("backup.json"), r#"{"name": "x", "created": "y"}"#).unwrap();
    assert_eq!(pc.system.restore().unwrap_err().to_string(), "The backup is damaged.");
    assert_eq!(pc.everything(), before);
}

#[test]
fn detects_mixed_missing_edited_and_standard_cursors() {
    let pc = Pc::new("detect");
    let empty = pc.system.snapshot().unwrap();
    assert_eq!((empty.detection.kind, empty.has_custom), (Kind::Standard, false));
    assert_eq!(empty.detection.name, "Windows Default");

    let pack = pc.use_pack("Neon Pack");
    fs::remove_file(pack.join("Hand.cur")).unwrap();
    pc.set("Wait", r"%SystemRoot%\cursors\aero_busy.ani");
    pc.registry().set_u32("CursorBaseSize", 48).unwrap();
    let edited = pc.system.snapshot().unwrap().detection;
    assert_eq!(
        edited.summary,
        "Custom set, 16/17 pointers from \"Neon Pack\", edited from \"Neon Pack\", size 48px, 1 file(s) missing"
    );
    assert_eq!(edited.pointers.iter().filter(|p| !p.exists).count(), 1);

    pc.system.install().unwrap();
    pc.set("Hand", pack.join("Arrow.cur").to_str().unwrap());
    let mixed = pc.system.snapshot().unwrap();
    assert_eq!((mixed.detection.kind, mixed.has_custom, mixed.installed), (Kind::Mixed, true, true));
    assert_eq!(mixed.detection.summary, "16/17 pointers are Pibby, the rest are custom, size 48px");

    let style = pc.folder.path().join(r"Microsoft\Windows\Cursors\arrow_eoa.cur");
    pc.system.uninstall().unwrap();
    pc.set("Arrow", Path::new(&style).to_str().unwrap());
    assert_eq!(pc.system.snapshot().unwrap().detection.kind, Kind::Accessibility);
}

/// Windows itself has to accept the files, not only our own reader.
#[test]
fn windows_can_load_every_pointer() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyCursor, LoadCursorFromFileW};

    let pc = Pc::new("load");
    pc.system.install().unwrap();
    for role in Role::ALL {
        let path: Vec<u16> = pc.get(role.name()).encode_utf16().chain([0]).collect();
        // SAFETY: `path` ends in a zero and outlives the call; the handle is only used once.
        let loaded = unsafe {
            let cursor = LoadCursorFromFileW(path.as_ptr());
            !cursor.is_null() && DestroyCursor(cursor) != 0
        };
        assert!(loaded, "{}: {}", role.name(), std::io::Error::last_os_error());
    }
}

/// A set that is only partly Pibby still needs the Pibby files after it was restored.
#[test]
fn a_partly_pibby_set_can_be_restored() {
    let pc = Pc::new("partly");
    let pack = pc.use_pack("Neon Pack");
    pc.system.install().unwrap();
    pc.set("Arrow", pack.join("Arrow.cur").to_str().unwrap());
    pc.registry().set_string("", "Neon Pack").unwrap();
    let before = pc.system.snapshot().unwrap();
    assert_eq!((before.detection.kind, before.installed), (Kind::Mixed, false));

    pc.system.backup().unwrap();
    pc.system.install().unwrap();
    pc.system.uninstall().unwrap();
    pc.system.restore().unwrap();
    let after = pc.system.snapshot().unwrap().detection;
    assert_eq!(after.pointers.iter().filter(|p| !p.exists).count(), 0, "{}", after.summary);
    assert_eq!(after, before.detection);
}

/// The names of registry values keep the case they were first written in, but it has no meaning.
#[test]
fn upper_and_lower_case_names_are_the_same() {
    let pc = Pc::new("case");
    let file = pc.folder.path().join("mine.cur");
    fs::write(&file, "mine").unwrap();
    pc.set("arrow", file.to_str().unwrap());
    let before = (pc.everything(), pc.system.snapshot().unwrap());
    assert_eq!(before.1.detection.kind, Kind::Custom);
    pc.system.backup().unwrap();
    pc.system.install().unwrap();
    assert!(pc.system.snapshot().unwrap().installed);
    pc.system.restore().unwrap();
    assert_eq!(pc.everything(), before.0);
    assert_eq!(pc.system.snapshot().unwrap().detection, before.1.detection);
}
