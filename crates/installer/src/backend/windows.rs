//! Windows: cursors are registry values under `HKCU\Control Panel\Cursors` that point at files.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::ptr;

use anyhow::{Context, Result, bail};
use pibby_core::THEME;
use pibby_core::pointers::Role;
use pibby_core::windows::file_name;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type, Value};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_SETCURSORS, SPIF_SENDCHANGE, SystemParametersInfoW};

use super::{Detection, Kind, Pointer, Snapshot, payload};

const SYSTEM_SCHEMES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes";
/// Name of the unnamed "(Default)" value, which holds the name of the selected scheme.
const SCHEME_NAME: &str = "";
const SCHEME_SOURCE: &str = "Scheme Source";

const PIBBY: &str = crate::APP_NAME;
const STYLE: &str = "Windows pointer style";
const TOTAL: usize = Role::ALL.len();

/// What the pointer is called in Windows' own settings.
fn label(role: Role) -> &'static str {
    match role {
        Role::Arrow => "Normal select",
        Role::Help => "Help select",
        Role::AppStarting => "Working in background",
        Role::Wait => "Busy",
        Role::Crosshair => "Precision select",
        Role::IBeam => "Text select",
        Role::NWPen => "Handwriting",
        Role::No => "Unavailable",
        Role::SizeNS => "Vertical resize",
        Role::SizeWE => "Horizontal resize",
        Role::SizeNWSE => "Diagonal resize 1",
        Role::SizeNESW => "Diagonal resize 2",
        Role::SizeAll => "Move",
        Role::UpArrow => "Alternate select",
        Role::Hand => "Link select",
        Role::Pin => "Location select",
        Role::Person => "Person select",
    }
}

/// The pointer's file in the "Windows Default" scheme. `None`: built into Windows, no file.
fn default_file(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Arrow => "aero_arrow.cur",
        Role::Help => "aero_helpsel.cur",
        Role::AppStarting => "aero_working.ani",
        Role::Wait => "aero_busy.ani",
        Role::Crosshair | Role::IBeam => return None,
        Role::NWPen => "aero_pen.cur",
        Role::No => "aero_unavail.cur",
        Role::SizeNS => "aero_ns.cur",
        Role::SizeWE => "aero_ew.cur",
        Role::SizeNWSE => "aero_nwse.cur",
        Role::SizeNESW => "aero_nesw.cur",
        Role::SizeAll => "aero_move.cur",
        Role::UpArrow => "aero_up.cur",
        Role::Hand => "aero_link.cur",
        Role::Pin => "aero_pin.cur",
        Role::Person => "aero_person.cur",
    })
}

/// The contents of `backup.json`. The format is shared with the older Python version of the app.
#[derive(Serialize, Deserialize)]
struct Backup {
    platform: String,
    created: String,
    name: String,
    /// Registry value name -> what it was
    values: BTreeMap<String, Saved>,
    /// The selected scheme's name and its own registry value, if it is a user-made scheme
    scheme: Option<(String, Json, u32)>,
    files: Vec<SavedFile>,
}

/// A registry value as `[data, type number]`.
#[derive(Serialize, Deserialize)]
struct Saved(Json, u32);

#[derive(Serialize, Deserialize)]
struct SavedFile {
    original: String,
    copy: String,
}

impl Saved {
    fn new(value: &Value) -> Self {
        let bytes: &[u8] = value;
        let data = match value.ty() {
            Type::String | Type::ExpandString => text(value).unwrap_or_default().into(),
            Type::U32 | Type::U64 => bytes.iter().rev().fold(0u64, |n, &b| n << 8 | u64::from(b)).into(),
            _ => json!({ "bytes": bytes }), // nothing Windows uses for cursors, but keep it anyway
        };
        Self(data, value.ty().into())
    }

    fn write(&self, key: &Key, name: &str) -> Result<()> {
        let ty = Type::from(self.1);
        match (&self.0, ty) {
            (Json::String(s), Type::String) => key.set_string(name, s)?,
            (Json::String(s), Type::ExpandString) => key.set_expand_string(name, s)?,
            (Json::Number(n), Type::U32) => {
                let n = n.as_u64().and_then(|n| u32::try_from(n).ok());
                key.set_u32(name, n.context("The backup holds a number that is too big.")?)?;
            }
            (Json::Number(n), Type::U64) => {
                key.set_u64(name, n.as_u64().context("The backup holds a number that is too big.")?)?;
            }
            (Json::Null, _) => key.set_bytes(name, ty, &[])?,
            (Json::Object(o), _) if o.contains_key("bytes") => {
                let bytes: Vec<u8> = serde_json::from_value(o["bytes"].clone())?;
                key.set_bytes(name, ty, &bytes)?;
            }
            (Json::Array(lines), Type::MultiString) => {
                let lines: Vec<&str> = lines.iter().filter_map(Json::as_str).collect();
                key.set_multi_string(name, &lines)?;
            }
            _ => bail!("The backup has unexpected data for \"{name}\"."),
        }
        Ok(())
    }
}

/// The text of a string value; `None` for numbers and other kinds.
fn text(value: &Value) -> Option<String> {
    matches!(value.ty(), Type::String | Type::ExpandString)
        .then(|| String::from_utf16_lossy(value.as_wide()).trim_end_matches('\0').to_owned())
}

pub struct System {
    /// Usually `%LOCALAPPDATA%`
    root: PathBuf,
    /// Registry key below HKEY_CURRENT_USER
    key: String,
    system_cursors: PathBuf,
    /// Where Windows puts the pointers made by its accessibility settings
    accessibility_cursors: PathBuf,
    /// Tell Windows to load the new cursors after a change
    apply: bool,
}

impl System {
    pub fn from_env() -> Result<Self> {
        let local = super::env_dir("LOCALAPPDATA").context("%LOCALAPPDATA% is not set")?;
        let test_key = std::env::var("PIBBY_TEST_REGKEY").ok();
        Ok(Self {
            apply: test_key.is_none() && !super::env_is_set("PIBBY_NO_APPLY"),
            key: test_key.unwrap_or_else(|| r"Control Panel\Cursors".into()),
            system_cursors: windows_cursors(),
            accessibility_cursors: local.join(r"Microsoft\Windows\Cursors"),
            root: super::env_dir("PIBBY_TEST_ROOT").unwrap_or(local),
        })
    }

    /// For tests: works on its own folder and registry key, and never changes the real cursors.
    #[doc(hidden)]
    pub fn for_test(root: &Path, key: &str) -> Self {
        Self {
            root: root.to_owned(),
            key: key.to_owned(),
            system_cursors: windows_cursors(),
            accessibility_cursors: root.join(r"Microsoft\Windows\Cursors"),
            apply: false,
        }
    }

    /// The app's own folder: settings and backup.
    pub fn data_dir(&self) -> PathBuf {
        self.root.join(THEME)
    }

    fn backup_dir(&self) -> PathBuf {
        self.data_dir().join("backup")
    }

    fn install_dir(&self) -> PathBuf {
        self.root.join("Cursors").join(THEME)
    }

    fn installed_file(&self, role: Role) -> String {
        self.install_dir().join(file_name(role)).to_string_lossy().into_owned()
    }

    fn schemes_key(&self) -> String {
        format!(r"{}\Schemes", self.key)
    }

    // ---- state

    pub fn snapshot(&self) -> Result<Snapshot> {
        let values = Values::read(CURRENT_USER, &self.key)?;
        let detection = self.detect(&values)?;
        Ok(Snapshot {
            installed: self.is_ours(&comparable(&values.text(Role::Arrow.name()))),
            backup: super::read_backup_info(&self.backup_dir()),
            has_custom: matches!(detection.kind, Kind::Custom | Kind::Mixed | Kind::Accessibility),
            detection,
        })
    }

    fn is_ours(&self, comparable_path: &str) -> bool {
        is_inside(comparable_path, &self.install_dir())
    }

    /// Comparable form of a pointer's setting. Empty means the built-in default pointer.
    fn setting(&self, role: Role, value: &str) -> String {
        if !expand(value).trim().is_empty() {
            return comparable(value);
        }
        default_file(role).map_or_else(String::new, |f| comparable(&self.system_cursors.join(f).to_string_lossy()))
    }

    /// Scheme name -> comma-separated list of files. The user's own schemes replace Windows' ones.
    fn schemes(&self) -> Result<Vec<(String, String)>> {
        let mut out: Vec<(String, String)> = Vec::new();
        // Windows' own list only helps to find a nicer name, so it's no problem if it can't be read
        for (name, value) in Values::read(LOCAL_MACHINE, SYSTEM_SCHEMES).unwrap_or_default().0 {
            // "Windows Aero" is what the Pointers dialog shows as "Windows Default"
            let name = if name == "Windows Aero" { "Windows Default".into() } else { name };
            out.extend(text(&value).map(|files| (name, files)));
        }
        for (name, value) in Values::read(CURRENT_USER, &self.schemes_key())?.0 {
            let Some(files) = text(&value) else { continue };
            match out.iter_mut().find(|(known, _)| same_name(known, &name)) {
                Some(scheme) => scheme.1 = files,
                None => out.push((name, files)),
            }
        }
        Ok(out)
    }

    fn origin(&self, setting: &str, path: &str) -> Origin {
        if setting.trim().is_empty() {
            Origin::BuiltIn
        } else if self.is_ours(path) {
            Origin::Pibby
        } else if is_inside(path, &self.system_cursors) {
            Origin::Windows
        } else if is_inside(path, &self.accessibility_cursors) {
            Origin::Accessibility
        } else {
            Origin::Custom
        }
    }

    /// The known scheme that has the most of these pointers, and whether it has all of them.
    /// `current` is in the order of `Role::ALL`; the first scheme wins a tie.
    fn best_scheme(&self, current: &[String]) -> Result<(String, bool)> {
        let mut best = (String::new(), 0);
        for (name, files) in self.schemes()? {
            let files = files.split(',').chain(std::iter::repeat(""));
            let pointers = Role::ALL.into_iter().zip(files).zip(current);
            let score = pointers.filter(|((role, file), path)| self.setting(*role, file) == **path).count();
            if score > best.1 {
                best = (name, score);
            }
        }
        Ok((best.0, best.1 == TOTAL))
    }

    /// Works out which cursor set is in use: where each pointer comes from, which known scheme it
    /// matches, which folder/pack custom pointers live in, and missing files.
    fn detect(&self, values: &Values) -> Result<Detection> {
        let settings = Role::ALL.map(|role| values.text(role.name()));
        let current: Vec<String> =
            Role::ALL.iter().zip(&settings).map(|(&role, setting)| self.setting(role, setting)).collect();
        let origins: Vec<Origin> =
            settings.iter().zip(&current).map(|(setting, path)| self.origin(setting, path)).collect();
        let count = |origin: Origin| origins.iter().filter(|&&o| o == origin).count();
        let (ours, custom) = (count(Origin::Pibby), count(Origin::Custom));

        // written as the user has it, not in the lower-case comparable form
        let custom_files: Vec<PathBuf> = settings
            .iter()
            .zip(&origins)
            .filter(|&(_, &origin)| origin == Origin::Custom)
            .map(|(setting, _)| normalize(&expand(setting)))
            .collect();
        let source = common_folder(&custom_files);
        let pack = source.as_deref().map(pack_name).unwrap_or_default();

        let scheme = values.text(SCHEME_NAME);
        let (best, exact) = self.best_scheme(&current)?;
        let exact_name = if exact { best.as_str() } else { "" };
        let first_named = |names: [&str; 4]| names.into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_owned();
        let (kind, name) = if ours == TOTAL {
            (Kind::Pibby, PIBBY.to_owned())
        } else if ours > 0 {
            (Kind::Mixed, format!("{PIBBY} (partly)"))
        } else if custom > 0 {
            (Kind::Custom, first_named([exact_name, &scheme, &pack, "Custom cursors"]))
        } else if count(Origin::Accessibility) > 0 {
            (Kind::Accessibility, format!("{STYLE} (Accessibility)"))
        } else {
            (Kind::Standard, first_named([exact_name, &scheme, "", "Windows Default"]))
        };

        let mut summary = vec![match kind {
            Kind::Custom if pack.is_empty() => format!("Custom set, {custom}/{TOTAL} pointers"),
            Kind::Custom => format!("Custom set, {custom}/{TOTAL} pointers from \"{pack}\""),
            Kind::Mixed => {
                let rest = if custom > 0 { "custom" } else { "Windows" };
                format!("{ours}/{TOTAL} pointers are Pibby, the rest are {rest}")
            }
            Kind::Accessibility => "Recoloured or resized by Windows accessibility settings".into(),
            Kind::Standard | Kind::Missing => "Built-in Windows cursors".into(),
            Kind::Pibby => format!("All {TOTAL} pointers installed"),
        }];
        if matches!(kind, Kind::Custom | Kind::Standard) && !exact && !scheme.is_empty() && scheme == best {
            summary.push(format!("edited from \"{best}\""));
        }
        if let Some(size) = values.get("CursorBaseSize").and_then(|v| u32::try_from(v.clone()).ok())
            && size != 32
        {
            summary.push(format!("size {size}px"));
        }

        let mut pointers = Vec::new();
        for (((role, setting), path), origin) in Role::ALL.into_iter().zip(settings).zip(&current).zip(origins) {
            pointers.push(Pointer {
                label: label(role),
                origin: origin.text().into(),
                exists: path.is_empty() || Path::new(path).is_file(),
                file: match &source {
                    _ if setting.is_empty() => "(default)".into(),
                    Some(folder) => shorten(setting, folder),
                    None => setting,
                },
            });
        }
        let missing = pointers.iter().filter(|p| !p.exists).count();
        if missing > 0 {
            summary.push(format!("{missing} file(s) missing"));
        }
        Ok(Detection { name, kind, summary: summary.join(", "), source, pointers })
    }

    // ---- actions

    pub fn backup(&self) -> Result<()> {
        let values = Values::read(CURRENT_USER, &self.key)?;
        let scheme_name = values.text(SCHEME_NAME);
        let scheme = Values::read(CURRENT_USER, &self.schemes_key())?
            .0
            .into_iter()
            .find(|(name, _)| !name.is_empty() && same_name(name, &scheme_name))
            .map(|(name, value)| {
                let Saved(data, ty) = Saved::new(&value);
                (name, data, ty)
            });

        super::replace_backup(&self.backup_dir(), |folder| {
            let copies = folder.join("files");
            fs::create_dir(&copies)?;
            let mut files: Vec<SavedFile> = Vec::new();
            for path in values.0.iter().filter_map(|(_, value)| text(value)) {
                let original = expand(&path);
                let source = Path::new(&original);
                let known = files.iter().any(|f| comparable(&f.original) == comparable(&original));
                let (true, false, false) = (source.is_file(), known, self.is_ours(&comparable(&original))) else {
                    continue;
                };
                let name = source.file_name().unwrap_or_default().to_string_lossy();
                let copy = format!("{:02}_{name}", files.len());
                fs::copy(source, copies.join(&copy)).with_context(|| format!("Can't copy {original}"))?;
                files.push(SavedFile { original, copy });
            }
            Ok(serde_json::to_value(Backup {
                platform: "windows".into(),
                created: super::now(),
                name: if scheme_name.is_empty() { "Windows Default".into() } else { scheme_name },
                values: values.0.iter().map(|(name, value)| (name.clone(), Saved::new(value))).collect(),
                scheme,
                files,
            })?)
        })
    }

    fn write_files(&self) -> Result<()> {
        let folder = self.install_dir();
        fs::create_dir_all(&folder).with_context(|| format!("Can't create {}", folder.display()))?;
        for (role, data) in payload::CURSORS {
            let file = self.installed_file(role);
            fs::write(&file, data).with_context(|| format!("Can't write {file}"))?;
        }
        Ok(())
    }

    pub fn install(&self) -> Result<()> {
        self.write_files()?;
        let key = CURRENT_USER.create(&self.key)?;
        for role in Role::ALL {
            key.set_expand_string(role.name(), self.installed_file(role))?;
        }
        let files = Role::ALL.map(|role| self.installed_file(role)).join(",");
        CURRENT_USER.create(self.schemes_key())?.set_expand_string(THEME, files)?;
        key.set_string(SCHEME_NAME, THEME)?;
        key.set_u32(SCHEME_SOURCE, 1)?; // a scheme made by the user
        self.apply_changes()
    }

    /// Switches to the "Windows Default" cursors and removes ours.
    pub fn uninstall(&self) -> Result<()> {
        let key = CURRENT_USER.create(&self.key)?;
        for role in Role::ALL {
            let file = default_file(role).filter(|f| self.system_cursors.join(f).exists());
            let value = file.map_or_else(String::new, |f| format!(r"%SystemRoot%\cursors\{f}"));
            key.set_expand_string(role.name(), value)?;
        }
        key.set_string(SCHEME_NAME, "Windows Default")?;
        key.set_u32(SCHEME_SOURCE, 2)?; // a scheme that comes with Windows
        self.apply_changes()?;
        self.remove_ours();
        Ok(())
    }

    pub fn restore(&self) -> Result<()> {
        let backup: Backup = super::read_backup(&self.backup_dir())?;
        // Bring back deleted cursor files. Where that isn't allowed, use the copy in the backup.
        let mut redirect = BTreeMap::new();
        for file in &backup.files {
            let original = Path::new(&file.original);
            if original.exists() {
                continue;
            }
            // only ever a plain file name; anything else can't be from a real backup
            let name = Path::new(&file.copy).file_name().unwrap_or(OsStr::new("?"));
            let copy = self.backup_dir().join("files").join(name);
            let folder = original.parent().unwrap_or(original);
            if fs::create_dir_all(folder).and_then(|()| fs::copy(&copy, original)).is_err() {
                redirect.insert(comparable(&file.original), copy.to_string_lossy().into_owned());
            }
        }
        // The backed-up set can use some of our pointers itself, next to others
        let is_ours = |Saved(data, _): &Saved| data.as_str().is_some_and(|path| self.is_ours(&comparable(path)));
        let ours_needed = backup.values.values().any(is_ours);
        if ours_needed {
            self.write_files()?;
        }
        let redirected = |path: &str| redirect.get(&comparable(path)).map_or(path, String::as_str).to_owned();

        let key = CURRENT_USER.create(&self.key)?;
        for (name, Saved(data, ty)) in &backup.values {
            let data = match data {
                Json::String(path) if !path.is_empty() => redirected(path).into(),
                other => other.clone(),
            };
            Saved(data, *ty).write(&key, name)?;
        }
        // Settings that didn't exist back then: installing or uninstalling has added them
        for name in Role::ALL.map(Role::name).into_iter().chain([SCHEME_NAME, SCHEME_SOURCE]) {
            if !backup.values.keys().any(|saved| same_name(saved, name)) {
                let _ = key.remove_value(name); // fails if there is none, which is fine
            }
        }
        if let Some((name, data, ty)) = &backup.scheme {
            let data = match data {
                Json::String(files) => files.split(',').map(redirected).collect::<Vec<_>>().join(",").into(),
                other => other.clone(),
            };
            Saved(data, *ty).write(&CURRENT_USER.create(self.schemes_key())?, name)?;
        }
        self.apply_changes()?;
        if !ours_needed {
            self.remove_ours();
        }
        Ok(())
    }

    /// Clean-up after another cursor set was selected. Leftovers do no harm, so errors are ignored.
    fn remove_ours(&self) {
        if let Ok(schemes) = CURRENT_USER.options().read().write().open(self.schemes_key()) {
            let _ = schemes.remove_value(THEME);
        }
        let _ = fs::remove_dir_all(self.install_dir());
    }

    /// Makes Windows load the cursors that are now in the registry.
    fn apply_changes(&self) -> Result<()> {
        if !self.apply {
            return Ok(());
        }
        // SAFETY: SPI_SETCURSORS takes no data, so the null pointer is what Windows expects.
        let ok = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, ptr::null_mut(), SPIF_SENDCHANGE) };
        if ok == 0 {
            return Err(std::io::Error::last_os_error()).context("Windows didn't load the new cursors");
        }
        Ok(())
    }
}

/// Where a pointer comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    BuiltIn,
    Pibby,
    Windows,
    Accessibility,
    Custom,
}

impl Origin {
    fn text(self) -> &'static str {
        match self {
            Self::BuiltIn => "Windows (built-in default)",
            Self::Pibby => PIBBY,
            Self::Windows => "Windows",
            Self::Accessibility => STYLE,
            Self::Custom => "Custom",
        }
    }
}

/// Everything in a registry key, read at once.
#[derive(Default)]
struct Values(Vec<(String, Value)>);

impl Values {
    /// There are none if the key doesn't exist.
    fn read(root: &Key, path: &str) -> Result<Self> {
        const FILE_NOT_FOUND: u32 = 0x8007_0002;
        match root.open(path) {
            Ok(key) => Ok(Self(key.values()?.collect())),
            Err(e) if e.code().0 as u32 == FILE_NOT_FOUND => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("Can't read the registry key {path}")),
        }
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(n, _)| same_name(n, name)).map(|(_, value)| value)
    }

    /// Empty if there is no such text.
    fn text(&self, name: &str) -> String {
        self.get(name).and_then(text).unwrap_or_default()
    }
}

/// Windows doesn't tell upper and lower case apart in the names of registry values.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn windows_cursors() -> PathBuf {
    super::env_dir("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()).join("Cursors")
}

/// Fills in `%NAME%` parts, as Windows does for the paths in these settings.
fn expand(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%').and_then(|(name, tail)| Some((std::env::var(name).ok()?, tail))) {
            Some((value, tail)) => {
                out.push_str(&value);
                rest = tail;
            }
            None => {
                out.push('%'); // not a known variable: leave it as it is
                rest = after;
            }
        }
    }
    out + rest
}

/// Resolves `.`, `..`, `/` and doubled separators, without looking at the disk.
fn normalize(path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in Path::new(path.trim()).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// A form in which two spellings of the same path are equal.
fn comparable(path: &str) -> String {
    normalize(&expand(path)).to_string_lossy().to_lowercase()
}

fn is_inside(comparable_path: &str, folder: &Path) -> bool {
    Path::new(comparable_path).starts_with(comparable(&folder.to_string_lossy()))
}

/// The deepest folder all files are in. On different drives: the first file's folder.
fn common_folder(files: &[PathBuf]) -> Option<PathBuf> {
    let first = files.first()?.parent()?;
    let shared = |folder: &Path| files.iter().all(|f| is_inside(&f.to_string_lossy().to_lowercase(), folder));
    Some(first.ancestors().find(|folder| shared(folder)).unwrap_or(first).to_owned())
}

/// A cursor pack is named after its folder, or the one above if that is just called "cursors".
fn pack_name(folder: &Path) -> String {
    let name = |folder: &Path| folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match name(folder).to_lowercase().as_str() {
        "cursors" | "cursor" => folder.parent().map(name).unwrap_or_default(),
        _ => name(folder),
    }
}

/// Leaves out the folder from a path inside it; that folder is shown above the list.
fn shorten(file: String, folder: &Path) -> String {
    let full = normalize(&expand(&file));
    if !is_inside(&comparable(&file), folder) || full.components().eq(folder.components()) {
        return file;
    }
    let short: PathBuf = full.components().skip(folder.components().count()).collect();
    short.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_only_known_variables() {
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(expand(r"%SystemRoot%\x.cur"), format!(r"{root}\x.cur"));
        assert_eq!(expand(r"%systemroot%%SYSTEMROOT%"), format!("{root}{root}"));
        for same in ["", "100%", "%no such thing%", "%%", "a%b", r"C:\50% off\%x"] {
            assert_eq!(expand(same), same);
        }
        assert_eq!(expand("5%%SystemRoot%"), format!("5%{root}"));
    }

    #[test]
    fn normalizes_paths() {
        for (path, expected) in [
            (r"C:\a\.\b\..\c.cur", r"C:\a\c.cur"),
            (r"C:/a//b.cur", r"C:\a\b.cur"),
            (r"C:\..\a", r"C:\..\a"),
            (r"\\server\share\x\..\y", r"\\server\share\y"),
            ("", ""),
        ] {
            assert_eq!(normalize(path), Path::new(expected), "{path}");
        }
    }

    #[test]
    fn finds_the_pack_of_custom_files() {
        let folder = |files: &[&str]| common_folder(&files.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(folder(&[]), None);
        assert_eq!(folder(&[r"C:\Pack\a.cur", r"c:\pack\sub\b.cur"]).unwrap(), Path::new(r"C:\Pack"));
        assert_eq!(folder(&[r"C:\Pack\a.cur", r"C:\Package\b.cur"]).unwrap(), Path::new(r"C:\"));
        assert_eq!(folder(&[r"C:\Pack\a.cur", r"D:\b.cur"]).unwrap(), Path::new(r"C:\Pack"));
        assert_eq!(pack_name(Path::new(r"C:\Neon Pack\Cursors")), "Neon Pack");
        assert_eq!(pack_name(Path::new(r"C:\Neon Pack")), "Neon Pack");
        assert_eq!(pack_name(Path::new(r"C:\")), "");
    }

    #[test]
    fn a_similar_folder_name_is_not_inside() {
        assert!(is_inside(r"c:\x\pibby\a.ani", Path::new(r"C:\X\Pibby")));
        assert!(!is_inside(r"c:\x\pibby2\a.ani", Path::new(r"C:\X\Pibby")));
    }
}
