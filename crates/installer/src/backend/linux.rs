//! Linux: cursors are themes, i.e. folders in `~/.icons` or `/usr/share/icons`, and every desktop
//! remembers the selected theme's name in its own place.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pibby_core::THEME;
use serde::{Deserialize, Serialize};

use super::{Detection, Kind, Pointer, Snapshot, payload};

/// Name, settings schema and key of the desktops that use GSettings.
const GSETTINGS: [(&str, &str, &str); 3] = [
    ("Gnome", "org.gnome.desktop.interface", "cursor-theme"),
    ("Cinnamon", "org.cinnamon.desktop.interface", "cursor-theme"),
    ("Mate", "org.mate.peripherals-mouse", "cursor-theme"),
];
const XFCE: [&str; 4] = ["-c", "xsettings", "-p", "/Gtk/CursorThemeName"];

/// Themes that come with common systems, so there is no need to offer a backup.
const STOCK: [&str; 14] = [
    "",
    "default",
    "Adwaita",
    "breeze_cursors",
    "Breeze",
    "Breeze_Snow",
    "DMZ-White",
    "DMZ-Black",
    "Yaru",
    "Bibata-Modern-Classic",
    "Pop",
    "elementary",
    "whiteglass",
    "redglass",
];

/// The main pointers: today's name, the old X11 name, and what the pointer is for.
const POINTERS: [(&str, &str, &str); 15] = [
    ("default", "left_ptr", "Normal select"),
    ("text", "xterm", "Text select"),
    ("pointer", "hand2", "Link select"),
    ("wait", "watch", "Busy"),
    ("progress", "left_ptr_watch", "Working in background"),
    ("help", "question_arrow", "Help select"),
    ("crosshair", "crosshair", "Precision select"),
    ("not-allowed", "crossed_circle", "Unavailable"),
    ("move", "fleur", "Move"),
    ("ns-resize", "sb_v_double_arrow", "Vertical resize"),
    ("ew-resize", "sb_h_double_arrow", "Horizontal resize"),
    ("nwse-resize", "bd_double_arrow", "Diagonal resize 1"),
    ("nesw-resize", "fd_double_arrow", "Diagonal resize 2"),
    ("pencil", "pencil", "Handwriting"),
    ("up-arrow", "sb_up_arrow", "Alternate select"),
];

/// The selected theme's name, everywhere it can be set.
#[derive(Serialize, Deserialize)]
struct ThemeSettings {
    /// Schema -> theme
    gsettings: BTreeMap<String, String>,
    xfce: Option<String>,
    kde: Option<String>,
    /// The text of `~/.icons/default/index.theme`
    default_index: Option<String>,
    /// Where `~/.icons/default` leads, if it is a link to a theme
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_link: Option<PathBuf>,
}

impl ThemeSettings {
    /// The theme in use: the first desktop that names one, else what the default theme refers to.
    fn theme(&self) -> &str {
        let desktops = GSETTINGS.iter().filter_map(|(_, schema, _)| self.gsettings.get(*schema));
        let mut names = desktops.chain(&self.kde).chain(&self.xfce);
        names.find(|name| !name.is_empty()).map_or_else(|| self.default_theme(), String::as_str)
    }

    fn default_theme(&self) -> &str {
        let inherits = value_of(self.default_index.as_deref().unwrap_or_default(), "Inherits");
        inherits.and_then(|names| names.split(',').next()).unwrap_or_default().trim()
    }

    fn uses(&self, theme: &str) -> bool {
        let mut names = self.gsettings.values().chain(&self.kde).chain(&self.xfce);
        names.any(|name| name == theme) || self.default_theme() == theme
    }

    /// Which desktop uses which theme, if they are not all the same.
    fn disagreement(&self) -> Option<String> {
        let gsettings = GSETTINGS
            .iter()
            .filter_map(|(desktop, schema, _)| Some((format!("{desktop} settings"), self.gsettings.get(*schema)?)));
        let kde = self.kde.iter().map(|theme| ("KDE Plasma".to_owned(), theme));
        let xfce = self.xfce.iter().map(|theme| ("Xfce".to_owned(), theme));
        let set: Vec<_> = gsettings.chain(kde).chain(xfce).filter(|(_, theme)| !theme.is_empty()).collect();
        if set.windows(2).all(|pair| pair[0].1 == pair[1].1) {
            return None;
        }
        let list: Vec<_> = set.iter().map(|(desktop, theme)| format!("{desktop}={theme}")).collect();
        Some(format!("desktops disagree: {}", list.join(", ")))
    }
}

/// The contents of `backup.json`. The format is shared with the older Python version of the app.
#[derive(Serialize, Deserialize)]
struct Backup {
    platform: String,
    created: String,
    name: String,
    settings: ThemeSettings,
    themes: Vec<SavedTheme>,
}

#[derive(Serialize, Deserialize)]
struct SavedTheme {
    original: PathBuf,
    copy: String,
}

pub struct System {
    home: PathBuf,
    /// Usually `~/.local/share`
    data: PathBuf,
    system_icons: Vec<PathBuf>,
    /// Whether to ask and change the running desktop
    run_commands: bool,
}

impl System {
    pub fn from_env() -> Result<Self> {
        let run_commands = !super::env_is_set("PIBBY_NO_APPLY");
        if let Some(root) = super::env_dir("PIBBY_TEST_ROOT") {
            return Ok(Self { run_commands, ..Self::for_test(&root) });
        }
        let home = std::env::home_dir().filter(|h| !h.as_os_str().is_empty()).context("$HOME is not set")?;
        let data = super::env_dir("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        Ok(Self { data, run_commands, ..Self::for_test(&home) })
    }

    /// For tests: works in its own folder and never touches the running desktop.
    #[doc(hidden)]
    pub fn for_test(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            data: home.join(".local/share"),
            system_icons: ["/usr/local/share/icons", "/usr/share/icons", "/usr/share/pixmaps"]
                .map(PathBuf::from)
                .into(),
            run_commands: false,
        }
    }

    /// The app's own folder: settings and backup.
    pub fn data_dir(&self) -> PathBuf {
        self.data.join(THEME)
    }

    fn backup_dir(&self) -> PathBuf {
        self.data_dir().join("backup")
    }

    fn icons(&self) -> PathBuf {
        self.home.join(".icons")
    }

    fn install_dir(&self) -> PathBuf {
        self.icons().join(THEME)
    }

    /// The folder of the default theme, whose `index.theme` names the real one.
    fn default_dir(&self) -> PathBuf {
        self.icons().join("default")
    }

    fn default_index(&self) -> PathBuf {
        self.default_dir().join("index.theme")
    }

    fn user_icons(&self) -> [PathBuf; 2] {
        [self.icons(), self.data.join("icons")]
    }

    // ---- state

    /// Runs a command and returns what it printed, or `None` if it isn't there or failed.
    fn ask(&self, program: &str, args: &[&str]) -> Option<String> {
        if !self.run_commands {
            return None;
        }
        run(Command::new(program).args(args))
    }

    /// Reads the current settings of every desktop we know.
    fn settings(&self) -> ThemeSettings {
        let gsettings = GSETTINGS.iter().filter_map(|&(_, schema, key)| {
            let theme = self.ask("gsettings", &["get", schema, key])?;
            Some((schema.to_owned(), theme.trim_matches(['\'', '"']).to_owned()))
        });
        let kde = read_text(&self.home.join(".config/kcminputrc")).unwrap_or_default();
        let kde_theme = kde.lines().filter_map(|line| line.split_once('='));
        ThemeSettings {
            gsettings: gsettings.collect(),
            xfce: self.ask("xfconf-query", &XFCE),
            kde: kde_theme
                .filter(|(key, _)| key.trim().eq_ignore_ascii_case("cursorTheme"))
                .last()
                .map(|(_, theme)| theme.trim().to_owned()),
            default_index: read_text(&self.default_index()),
            default_link: fs::read_link(self.default_dir()).ok(),
        }
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let settings = self.settings();
        let theme = settings.theme();
        let detection = self.detect(&settings);
        Ok(Snapshot {
            installed: theme == THEME && self.install_dir().is_dir(),
            backup: super::read_backup_info(&self.backup_dir()),
            has_custom: match detection.kind {
                Kind::Custom => true,
                Kind::Standard => !STOCK.contains(&theme),
                _ => false,
            },
            detection,
        })
    }

    /// The folder holding a theme's cursors and that theme's name, following `Inherits=` (which is
    /// how the "default" theme refers to the real one).
    fn find_theme(&self, name: &str, depth: usize) -> Option<(PathBuf, String)> {
        if !is_plain_name(name) || depth > 5 {
            return None;
        }
        let folders = || self.user_icons().into_iter().chain(self.system_icons.iter().cloned());
        if let Some(found) = folders().map(|f| f.join(name)).find(|f| f.join("cursors").is_dir()) {
            return Some((found, name.to_owned()));
        }
        folders().find_map(|folder| {
            let index = read_text(&folder.join(name).join("index.theme"))?;
            value_of(&index, "Inherits")?.split(',').find_map(|parent| self.find_theme(parent.trim(), depth + 1))
        })
    }

    /// Works out which theme is in use and which of the main pointers it has.
    fn detect(&self, settings: &ThemeSettings) -> Detection {
        let theme = settings.theme();
        let found = self.find_theme(if theme.is_empty() { "default" } else { theme }, 0);
        let (folder, real) = found.unzip();

        let index = folder.as_ref().and_then(|f| read_text(&f.join("index.theme"))).unwrap_or_default();
        let candidates = [value_of(&index, "Name"), real.as_deref(), Some(theme), Some("system default")];
        let name = candidates.into_iter().flatten().find(|n| !n.is_empty()).unwrap_or_default().to_owned();

        let mut covered = 0;
        let pointers = POINTERS.map(|(today, legacy, label)| {
            let file = folder.as_ref().and_then(|folder| {
                [today, legacy].map(|n| folder.join("cursors").join(n)).into_iter().find(|f| f.exists())
            });
            covered += usize::from(file.is_some());
            let (origin, file) = match (&file, &folder) {
                (Some(file), Some(folder)) => {
                    let short = file.strip_prefix(folder).unwrap_or(file);
                    (name.clone(), short.to_string_lossy().into_owned())
                }
                _ => ("Fallback".to_owned(), "(falls back to another theme)".to_owned()),
            };
            Pointer { label, origin, file, exists: true }
        });

        let is_users = |folder: &PathBuf| self.user_icons().iter().any(|icons| folder.starts_with(icons));
        let kind = match &folder {
            None => Kind::Missing,
            _ if theme == THEME || real.as_deref() == Some(THEME) => Kind::Pibby,
            Some(folder) if is_users(folder) => Kind::Custom,
            Some(_) => Kind::Standard,
        };
        let pointers_text = format!("{covered}/{} main pointers", POINTERS.len());
        let mut summary = match kind {
            Kind::Pibby => format!("{pointers_text} installed"),
            Kind::Custom => format!("Custom theme installed for your user, {pointers_text}"),
            Kind::Missing => "Selected theme isn't installed, so the desktop falls back to a default".into(),
            _ => format!("System theme, {pointers_text}"),
        };

        if let Some(disagreement) = settings.disagreement() {
            summary += &format!("; {disagreement}");
        }
        Detection { name, kind, summary, source: folder, pointers: pointers.into() }
    }

    // ---- actions

    pub fn backup(&self) -> Result<()> {
        let settings = self.settings();
        let theme = settings.theme().to_owned();
        super::replace_backup(&self.backup_dir(), |folder| {
            fs::create_dir(folder.join("themes"))?;
            let mut themes = Vec::new();
            // Themes installed by the user could get deleted: keep a copy
            let linked = settings.default_link.as_deref().and_then(Path::file_name).unwrap_or_default();
            let used = if theme.is_empty() { linked.to_string_lossy().into_owned() } else { theme.clone() };
            if is_plain_name(&used) && used != THEME {
                let mut folders = self.user_icons().into_iter().map(|icons| icons.join(&used));
                if let Some(original) = folders.find(|f| f.join("cursors").is_dir()) {
                    // The theme's folder can be a link itself; what counts is what it leads to
                    let files = original.canonicalize()?;
                    copy_tree(&files, &folder.join("themes").join(&used))?;
                    themes.push(SavedTheme { original, copy: used });
                }
            }
            Ok(serde_json::to_value(Backup {
                platform: "linux".into(),
                created: super::now(),
                name: if theme.is_empty() { "system default".into() } else { theme },
                settings,
                themes,
            })?)
        })
    }

    pub fn install(&self) -> Result<()> {
        self.unpack_theme()?;
        self.write_default_index(&format!("[Icon Theme]\nInherits={THEME}\n"))?;
        for (_, schema, key) in GSETTINGS {
            self.ask("gsettings", &["set", schema, key, THEME]);
        }
        self.select_xfce(THEME);
        self.select_kde(THEME);
        Ok(())
    }

    fn unpack_theme(&self) -> Result<()> {
        let icons = self.icons();
        super::remove_dir(&self.install_dir())?;
        fs::create_dir_all(&icons).with_context(|| format!("Can't create {}", icons.display()))?;
        tar::Archive::new(flate2::read::GzDecoder::new(payload::THEME_TAR_GZ))
            .unpack(&icons)
            .with_context(|| format!("Can't unpack the cursors to {}", icons.display()))
    }

    pub fn uninstall(&self) -> Result<()> {
        if self.settings().default_theme() == THEME {
            self.remove_default()?;
        }
        for (_, schema, key) in GSETTINGS {
            self.ask("gsettings", &["reset", schema, key]);
        }
        self.select_xfce("Adwaita");
        self.select_kde("breeze_cursors");
        super::remove_dir(&self.install_dir())
    }

    pub fn restore(&self) -> Result<()> {
        let backup: Backup = super::read_backup(&self.backup_dir())?;
        for theme in &backup.themes {
            if !theme.original.exists() && is_plain_name(&theme.copy) {
                remove_file(&theme.original)?; // a link that leads nowhere would be in the way
                copy_tree(&self.backup_dir().join("themes").join(&theme.copy), &theme.original)?;
            }
        }
        let settings = &backup.settings;
        let ours_needed = settings.uses(THEME);
        if ours_needed && !self.install_dir().exists() {
            self.unpack_theme()?;
        }
        match (&settings.default_link, &settings.default_index) {
            (Some(target), _) => {
                self.remove_default()?;
                let link = self.default_dir();
                symlink(target, &link).with_context(|| format!("Can't create the link {}", link.display()))?;
            }
            (None, Some(text)) => self.write_default_index(text)?,
            (None, None) => self.remove_default()?,
        }
        for (_, schema, key) in GSETTINGS {
            if let Some(theme) = settings.gsettings.get(schema) {
                self.ask("gsettings", &["set", schema, key, theme]);
            }
        }
        if let Some(theme) = settings.xfce.as_deref().filter(|t| !t.is_empty()) {
            self.select_xfce(theme);
        }
        if let Some(theme) = settings.kde.as_deref().filter(|t| !t.is_empty()) {
            self.select_kde(theme);
        }
        if !ours_needed {
            super::remove_dir(&self.install_dir())?;
        }
        Ok(())
    }

    fn select_xfce(&self, theme: &str) {
        let [channel, name, property, path] = XFCE;
        self.ask("xfconf-query", &[channel, name, property, path, "-s", theme]);
    }

    fn select_kde(&self, theme: &str) {
        self.ask("plasma-apply-cursortheme", &[theme]);
    }

    fn write_default_index(&self, text: &str) -> Result<()> {
        // Never write through a link: that would change the theme it leads to
        self.remove_default()?;
        let index = self.default_index();
        fs::create_dir_all(self.default_dir())
            .and_then(|()| fs::write(&index, text))
            .with_context(|| format!("Can't write {}", index.display()))
    }

    /// Removes the choice of a default theme, but nothing else that may be in its folder.
    fn remove_default(&self) -> Result<()> {
        let folder = self.default_dir();
        if folder.is_symlink() {
            return remove_file(&folder);
        }
        remove_file(&self.default_index())?;
        let _ = fs::remove_dir(&folder); // only works if it is empty now, which is the point
        Ok(())
    }
}

/// Deletes a file or link. It's fine if there is none.
fn remove_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e).with_context(|| format!("Can't delete {}", path.display())),
        _ => Ok(()),
    }
}

/// Runs a command for at most 10 seconds; its output if it succeeded.
fn run(command: &mut Command) -> Option<String> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    // Read on another thread: a child that prints more than the pipe holds waits for a reader,
    // and one that leaves something running in the background keeps the pipe open.
    let mut pipe = child.stdout.take()?;
    let (sender, output) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = pipe.read_to_end(&mut text);
        let _ = sender.send(text);
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let text = output.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
                return Some(String::from_utf8_lossy(&text).trim().to_owned());
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(Some(_)) => return None,
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait(); // or it stays behind as a zombie process
                return None;
            }
        }
    }
}

/// A file's text, if it can be read; broken characters don't matter for looking up a setting.
fn read_text(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|data| String::from_utf8_lossy(&data).into_owned())
}

/// The value of the first `key=value` line.
fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| Some(line.trim().strip_prefix(key)?.strip_prefix('=')?.trim()))
}

/// Whether a theme name is just a folder name, so it can't lead out of the icon folders.
fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None))
}

/// Copies a folder. Links stay links, which is how themes give one cursor many names.
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let copy = || -> io::Result<Vec<OsString>> {
        let kind = fs::symlink_metadata(from)?.file_type();
        if kind.is_symlink() {
            symlink(fs::read_link(from)?, to)?;
        } else if kind.is_file() {
            fs::copy(from, to)?;
        } else if kind.is_dir() {
            fs::create_dir_all(to)?;
            return fs::read_dir(from)?.map(|entry| Ok(entry?.file_name())).collect();
        }
        Ok(Vec::new())
    };
    let inside = copy().with_context(|| format!("Can't copy {} to {}", from.display(), to.display()))?;
    inside.iter().try_for_each(|name| copy_tree(&from.join(name), &to.join(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        assert_eq!(run(Command::new("echo").arg(" hi ")).as_deref(), Some("hi"));
        assert_eq!(run(&mut Command::new("false")), None);
        assert_eq!(run(&mut Command::new("no-such-program-here")), None);
        let long = "head -c 300000 /dev/zero | tr '\\0' x";
        assert_eq!(run(Command::new("sh").args(["-c", long])).unwrap().len(), 300_000);
    }

    #[test]
    fn theme_names_stay_inside_the_icon_folders() {
        for bad in ["", ".", "..", "/", "/etc", "a/b", "../x"] {
            assert!(!is_plain_name(bad), "{bad}");
        }
        assert!(is_plain_name("Bibata-Modern Classic"));
    }

    #[test]
    fn reads_theme_files() {
        let text = "[Icon Theme]\nNameX=no\n  Name = no\n Name=My theme \nInherits=a,b\n";
        assert_eq!(value_of(text, "Name"), Some("My theme"));
        assert_eq!(value_of(text, "Inherits"), Some("a,b"));
        assert_eq!(value_of(text, "Comment"), None);
    }
}
