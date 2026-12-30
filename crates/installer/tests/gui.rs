//! Clicks through the real app without a screen. Installing and restoring really happens, in a
//! temporary folder (and, on Windows, a registry key of its own).
// `clippy.toml` allows `unwrap` inside #[test] functions; this is for the helpers around them
#![allow(clippy::unwrap_used)]

use std::time::{Duration, Instant};

use eframe::egui::{Key, Role, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pibby_installer::backend::{Settings, System};
use pibby_installer::gui::App;
use tempfile::TempDir;

struct Pc {
    folder: TempDir,
    #[cfg(windows)]
    key: String,
}

impl Pc {
    #[cfg(windows)]
    fn new(test: &str) -> Self {
        let key = format!(r"Software\PibbyGlitchCursorTest-{}-gui-{test}", std::process::id());
        windows_registry::CURRENT_USER.create(&key).unwrap();
        Self { folder: tempfile::tempdir().unwrap(), key }
    }

    #[cfg(target_os = "linux")]
    fn new(_test: &str) -> Self {
        Self { folder: tempfile::tempdir().unwrap() }
    }

    fn system(&self) -> System {
        #[cfg(windows)]
        return System::for_test(self.folder.path(), &self.key);
        #[cfg(target_os = "linux")]
        return System::for_test(self.folder.path());
    }

    /// Selects cursors that didn't come with the system.
    fn use_custom_cursors(&self) {
        #[cfg(windows)]
        {
            let file = self.folder.path().join("Neon").join("arrow.cur");
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "arrow").unwrap();
            let key = windows_registry::CURRENT_USER.create(&self.key).unwrap();
            key.set_string("Arrow", file.to_str().unwrap()).unwrap();
        }
        #[cfg(target_os = "linux")]
        {
            let icons = self.folder.path().join(".icons");
            std::fs::create_dir_all(icons.join("Neon/cursors")).unwrap();
            std::fs::create_dir_all(icons.join("default")).unwrap();
            std::fs::write(icons.join("default/index.theme"), "[Icon Theme]\nInherits=Neon\n").unwrap();
        }
    }

    fn open_app(&self) -> Harness<'static, App> {
        let system = self.system();
        let first = system.snapshot().unwrap();
        let mut app = Harness::builder()
            .with_size(Vec2::new(1000.0, 900.0))
            .build_eframe(|cc| App::new(&cc.egui_ctx, system, first));
        app.run_steps(3);
        app
    }
}

#[cfg(windows)]
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = windows_registry::CURRENT_USER.remove_tree(&self.key);
    }
}

fn click(app: &mut Harness<App>, label: &str) {
    app.get_by_label(label).click();
    app.run_steps(3);
}

/// Waits for the background thread to get something done.
fn wait_for(app: &mut Harness<App>, label: &str) {
    let start = Instant::now();
    while app.query_by_label(label).is_none() {
        assert!(start.elapsed() < Duration::from_secs(20), "\"{label}\" never showed up");
        std::thread::sleep(Duration::from_millis(10));
        app.step();
    }
}

fn is_enabled(app: &Harness<App>, label: &str) -> bool {
    !app.get_by_label(label).accesskit_node().is_disabled()
}

fn is_ticked(app: &Harness<App>, label: &str) -> bool {
    app.get_by_label(label).accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
}

const BACK_UP: &str = "Back up my current cursors before installing";
const GLITCH: &str = "Glitch effect on every window";

#[test]
fn install_uninstall_and_restore_by_clicking() {
    let pc = Pc::new("all");
    pc.use_custom_cursors();
    let before = pc.system().snapshot().unwrap();
    assert!(before.has_custom);
    let mut app = pc.open_app();
    assert!(is_ticked(&app, BACK_UP), "custom cursors: a backup is offered");
    assert!(is_enabled(&app, "Install") && !is_enabled(&app, "Uninstall") && !is_enabled(&app, "Restore backup"));
    app.get_by_label("No backup yet.");

    click(&mut app, "Install");
    wait_for(&mut app, "OK");
    app.get_by_label_contains("Installed Successfully!");
    click(&mut app, "OK");
    assert!(app.query_by_label("OK").is_none());
    assert!(is_enabled(&app, "Reinstall") && is_enabled(&app, "Uninstall") && is_enabled(&app, "Restore backup"));
    assert!(!is_enabled(&app, BACK_UP) && !is_ticked(&app, BACK_UP));
    let now = pc.system().snapshot().unwrap();
    assert!(now.installed && now.backup.is_some());

    click(&mut app, "Uninstall");
    click(&mut app, "No");
    assert!(pc.system().snapshot().unwrap().installed, "No means no");
    click(&mut app, "Uninstall");
    app.key_press(Key::Escape);
    app.run_steps(3);
    assert!(app.query_by_label("Yes").is_none());
    click(&mut app, "Uninstall");
    click(&mut app, "Yes");
    wait_for(&mut app, "Install");
    assert!(!pc.system().snapshot().unwrap().installed);

    click(&mut app, "Restore backup");
    click(&mut app, "Yes");
    wait_for(&mut app, "OK");
    app.get_by_label("Your previous cursors are back.");
    assert_eq!(pc.system().snapshot().unwrap().detection, before.detection);
}

#[test]
fn an_existing_backup_is_only_replaced_after_asking() {
    let pc = Pc::new("replace");
    pc.use_custom_cursors();
    pc.system().backup().unwrap();
    let mut app = pc.open_app();
    click(&mut app, "Install");
    app.get_by_label_contains("Replace your existing backup");
    click(&mut app, "No");
    std::thread::sleep(Duration::from_millis(200));
    app.run_steps(3);
    assert!(!pc.system().snapshot().unwrap().installed, "No stops the whole install");
    click(&mut app, "Install");
    click(&mut app, "Yes");
    wait_for(&mut app, "Reinstall");
}

#[test]
fn changes_made_elsewhere_show_up_live() {
    let pc = Pc::new("live");
    let mut app = pc.open_app();
    assert!(!is_ticked(&app, BACK_UP));
    pc.system().install().unwrap();
    wait_for(&mut app, "Reinstall");
}

#[test]
fn details_and_credits_open_and_close() {
    let pc = Pc::new("windows");
    pc.system().install().unwrap();
    let mut app = pc.open_app();
    click(&mut app, "Details…");
    let all_rows = app.query_all_by_role(Role::Row).count();
    assert_eq!(all_rows, pc.system().snapshot().unwrap().detection.pointers.len());
    click(&mut app, "Close");
    assert!(app.query_by_role(Role::Row).is_none());

    click(&mut app, "Credits…");
    app.get_by_label("jarekboho: Coder");
    app.get_by_label("(Co-)Directors");
    click(&mut app, "Pibby: Apocalypse Team");
    assert!(app.query_by_label("(Co-)Directors").is_none(), "folded away");
    click(&mut app, "Close");
    assert!(app.query_by_label("jarekboho: Coder").is_none());
}

#[test]
fn the_glitch_box_is_remembered_and_texts_stay_readable_for_screen_readers() {
    let pc = Pc::new("glitch");
    let settings = Settings::new(&pc.system().data_dir());
    let mut app = pc.open_app();
    assert!(!is_ticked(&app, GLITCH));
    click(&mut app, GLITCH);
    assert!(settings.glitch_windows());
    for _ in 0..600 {
        app.step();
        app.get_by_label("Install"); // the real text, also while it looks scrambled
    }
    drop(app);
    let mut app = pc.open_app();
    assert!(is_ticked(&app, GLITCH));
    click(&mut app, GLITCH);
    assert!(!settings.glitch_windows());
}

#[test]
fn everything_works_with_only_the_keyboard() {
    let pc = Pc::new("keys");
    pc.use_custom_cursors();
    pc.system().backup().unwrap();
    let mut app = pc.open_app();
    let mut press = |key: Key| {
        app.key_press(key);
        app.run_steps(3);
        app.query_by_label("Yes").is_some()
    };
    // Tab goes through Details, both boxes, and then the Install button
    for _ in 0..4 {
        press(Key::Tab);
    }
    assert!(press(Key::Enter), "Enter on Install asks first");
    assert!(!press(Key::Enter), "Enter in the question means yes");
    wait_for(&mut app, "OK");
    app.key_press(Key::Enter);
    app.run_steps(3);
    assert!(app.query_by_label("OK").is_none(), "Enter closes the message");
    assert!(pc.system().snapshot().unwrap().installed);
}
