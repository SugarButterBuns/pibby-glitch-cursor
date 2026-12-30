//! Installs, backs up, uninstalls and restores for real, but in a temporary home folder.
#![cfg(target_os = "linux")]
// `clippy.toml` allows `unwrap` inside #[test] functions; this is for the helpers around them
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use pibby_installer::backend::{Kind, System};

/// A home folder with a selected custom theme in it.
fn home_with_theme() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let cursors = home.path().join(".icons/MyCustom/cursors");
    fs::create_dir_all(&cursors).unwrap();
    fs::write(cursors.join("default"), "custom").unwrap();
    symlink("default", cursors.join("left_ptr")).unwrap();
    fs::create_dir_all(home.path().join(".icons/default")).unwrap();
    fs::write(home.path().join(".icons/default/index.theme"), "[Icon Theme]\nInherits=MyCustom\n").unwrap();
    home
}

/// Every name exists, 88 of them as links that lead somewhere.
fn check_theme(theme: &Path) {
    let names: Vec<_> = fs::read_dir(theme.join("cursors")).unwrap().map(|e| e.unwrap().path()).collect();
    let links = names.iter().filter(|p| p.is_symlink()).count();
    assert_eq!((names.len(), links), (103, 88));
    assert!(names.iter().all(|p| p.is_file()), "a link leads nowhere");
    assert_eq!(fs::read_link(theme.join("cursors/left_ptr")).unwrap(), Path::new("default"));
}

#[test]
fn a_custom_theme_survives_install_and_restore() {
    let home = home_with_theme();
    let system = System::for_test(home.path());
    let mine = home.path().join(".icons/MyCustom");
    let theme = home.path().join(".icons/PibbyGlitchCursor");

    let first = system.snapshot().unwrap();
    assert_eq!((first.detection.kind, first.detection.name.as_str()), (Kind::Custom, "MyCustom"));
    assert!(first.has_custom && !first.installed && first.backup.is_none());

    system.backup().unwrap();
    system.install().unwrap();
    system.install().unwrap(); // Reinstall
    check_theme(&theme);
    let installed = system.snapshot().unwrap();
    assert!(installed.installed && !installed.has_custom);
    assert_eq!(installed.detection.kind, Kind::Pibby);
    assert_eq!(installed.detection.summary, "15/15 main pointers installed");
    assert_eq!(installed.backup.unwrap().name, "MyCustom");

    // The theme gets deleted, and still comes back
    fs::remove_dir_all(&mine).unwrap();
    system.uninstall().unwrap();
    assert!(!theme.exists() && !home.path().join(".icons/default/index.theme").exists());
    system.restore().unwrap();
    assert_eq!(fs::read_to_string(mine.join("cursors/default")).unwrap(), "custom");
    assert!(mine.join("cursors/left_ptr").is_symlink());
    assert_eq!(system.snapshot().unwrap().detection, first.detection);
}

#[test]
fn detects_missing_and_disagreeing_themes() {
    let home = home_with_theme();
    let system = System::for_test(home.path());
    fs::create_dir_all(home.path().join(".config")).unwrap();
    fs::write(home.path().join(".config/kcminputrc"), "[Mouse]\ncursorTheme=NoSuchTheme\n").unwrap();
    let missing = system.snapshot().unwrap();
    assert_eq!((missing.detection.kind, missing.has_custom), (Kind::Missing, false));
    assert_eq!(missing.detection.name, "NoSuchTheme");
}

/// The script for people who don't want the app.
fn run_install_sh(home: &Path) {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("install.sh"), pibby_core::linux::install_sh()).unwrap();
    let theme = pibby_core::linux::theme_tar_gz().unwrap();
    fs::write(folder.path().join("PibbyGlitchCursor.tar.gz"), theme).unwrap();
    let status = Command::new("sh")
        .arg(folder.path().join("install.sh"))
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("GSETTINGS_BACKEND", "memory")
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn install_sh_works() {
    let home = tempfile::tempdir().unwrap();
    run_install_sh(home.path());
    check_theme(&home.path().join(".icons/PibbyGlitchCursor"));
}

/// Some tools select a theme by making `~/.icons/default` a link to it.
#[test]
fn a_linked_default_theme_is_not_overwritten() {
    let home = home_with_theme();
    let icons = home.path().join(".icons");
    let (mine, default) = (icons.join("MyCustom"), icons.join("default"));
    let text = "[Icon Theme]\nName=Mine\n";
    fs::write(mine.join("index.theme"), text).unwrap();
    fs::remove_dir_all(&default).unwrap();
    symlink("MyCustom", &default).unwrap();
    let system = System::for_test(home.path());

    system.backup().unwrap();
    system.install().unwrap();
    assert_eq!(fs::read_to_string(mine.join("index.theme")).unwrap(), text, "the user's theme was changed");
    assert!(system.snapshot().unwrap().installed);
    system.uninstall().unwrap();
    fs::remove_dir_all(&mine).unwrap();
    system.restore().unwrap();
    assert_eq!(fs::read_link(&default).unwrap(), Path::new("MyCustom"));
    assert_eq!(fs::read_to_string(mine.join("index.theme")).unwrap(), text);

    run_install_sh(home.path());
    assert_eq!(fs::read_to_string(mine.join("index.theme")).unwrap(), text, "install.sh changed the user's theme");
    assert!(system.snapshot().unwrap().installed);
}

/// The backup has to hold the files themselves, also when the theme's folder is only a link.
#[test]
fn a_linked_theme_folder_is_backed_up_with_its_files() {
    let home = home_with_theme();
    let theme = home.path().join(".icons/MyCustom");
    let elsewhere = home.path().join("my-themes");
    fs::rename(&theme, &elsewhere).unwrap();
    symlink("../my-themes", &theme).unwrap();
    let system = System::for_test(home.path());
    system.backup().unwrap();
    system.install().unwrap();
    fs::remove_dir_all(&elsewhere).unwrap();
    system.restore().unwrap();
    assert_eq!(fs::read_to_string(theme.join("cursors/default")).unwrap(), "custom");
}

#[test]
fn our_theme_selected_but_deleted_is_missing() {
    let home = tempfile::tempdir().unwrap();
    let system = System::for_test(home.path());
    system.install().unwrap();
    fs::remove_dir_all(home.path().join(".icons/PibbyGlitchCursor")).unwrap();
    let now = system.snapshot().unwrap();
    assert_eq!((now.detection.kind, now.installed), (Kind::Missing, false));
}
