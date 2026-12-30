//! Builds everything that is not plain `cargo build`:
//!
//! ```text
//! cargo xtask cursors      cursor files  -> dist/windows, dist/linux, dist/*-linux.zip
//! cargo xtask credits      credits list  -> CREDITS.md, dist/CREDITS.md
//! cargo xtask installer    installer app -> dist/ (.exe on Windows, .AppImage on Linux)
//! ```
//!
//! The AppImage also needs `appimagetool` (in PATH, or `appimagetool-x86_64.AppImage` in the
//! project folder) from <https://github.com/AppImage/appimagetool/releases>.

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, bail};
use pibby_core::pointers::Role;
use pibby_core::{THEME, credits, linux, windows};

const APP: &str = "PibbyGlitchCursorInstaller";
const USAGE: &str = "usage: cargo xtask <cursors | credits | installer>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["cursors"] => build_cursors(),
        ["credits"] => write_credits(),
        ["installer"] => build_installer(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    let this_crate = Path::new(env!("CARGO_MANIFEST_DIR"));
    this_crate.ancestors().nth(2).expect("this crate is in crates/xtask").to_owned()
}

/// Where cargo puts what it builds.
fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), |dir| root().join(dir))
}

fn write(path: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    let data = data.as_ref();
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    }
    fs::write(path, data).with_context(|| format!("writing {}", path.display()))?;
    println!("  {}  ({} bytes)", path.display(), data.len());
    Ok(())
}

fn build_cursors() -> Result<()> {
    let dist = root().join("dist");
    println!("Built:");
    for role in Role::ALL {
        write(&dist.join("windows").join(windows::file_name(role)), windows::ani_file(role))?;
    }
    write(&dist.join("windows/install.inf"), windows::inf_file())?;

    let tar_name = format!("{THEME}.tar.gz");
    let theme = linux::theme_tar_gz()?;
    write(&dist.join("linux").join(&tar_name), &theme)?;
    write(&dist.join("linux/install.sh"), linux::install_sh())?;
    write(&dist.join(format!("{THEME}-linux.zip")), linux_zip(&tar_name, &theme)?)
}

/// Theme and script in one zip, with the script marked executable: easy to copy to a Linux PC.
fn linux_zip(tar_name: &str, theme: &[u8]) -> Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default()); // fixed, so rebuilding gives the same file
    zip.start_file("install.sh", options.unix_permissions(0o755))?;
    zip.write_all(linux::install_sh().as_bytes())?;
    zip.start_file(tar_name, options.unix_permissions(0o644))?;
    zip.write_all(theme)?;
    Ok(zip.finish()?.into_inner())
}

fn write_credits() -> Result<()> {
    let text = credits::markdown();
    write(&root().join("CREDITS.md"), &text)?;
    write(&root().join("dist/CREDITS.md"), &text)
}

fn run(command: &mut Command) -> Result<()> {
    println!("> {command:?}");
    let status = command.status().with_context(|| format!("starting {}", command.get_program().display()))?;
    if !status.success() {
        bail!("{} failed ({status})", command.get_program().display());
    }
    Ok(())
}

fn build_installer() -> Result<()> {
    build_cursors()?; // make sure dist/ is current
    if cfg!(windows) {
        build_exe()
    } else if cfg!(target_os = "linux") {
        build_appimage()
    } else {
        bail!("the installer app only exists for Windows and Linux")
    }
}

/// The release .exe is built with Microsoft's toolchain: it comes with the tool that puts the icon
/// and version number into the file.
fn build_exe() -> Result<()> {
    const TOOLCHAIN: &str = "stable-x86_64-pc-windows-msvc";
    const TARGET: &str = "x86_64-pc-windows-msvc";
    let mut cargo = Command::new("rustup");
    cargo.current_dir(root()).args(["run", TOOLCHAIN, "cargo", "build", "--release", "--locked"]);
    cargo.args(["--package", "pibby-installer", "--target", TARGET]);
    // This program was itself started by cargo, which left its own compiler paths in here
    for name in ["CARGO", "RUSTC", "RUSTDOC", "RUSTUP_TOOLCHAIN"] {
        cargo.env_remove(name);
    }
    cargo.env("PIBBY_REQUIRE_ICON", "1");
    run(&mut cargo)?;
    let exe = fs::read(target_dir().join(TARGET).join("release").join(format!("{APP}.exe")))?;
    write(&root().join(format!("dist/{APP}.exe")), exe)?;
    println!("\nBuilt version {}", env!("CARGO_PKG_VERSION"));
    Ok(())
}

#[cfg(not(unix))]
fn build_appimage() -> Result<()> {
    bail!("an AppImage can only be built on Linux")
}

#[cfg(unix)]
fn build_appimage() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let root = root();
    let Some(tool) = find_appimagetool(&root) else {
        bail!(
            "appimagetool not found. Download appimagetool-x86_64.AppImage from\n\
             https://github.com/AppImage/appimagetool/releases, chmod +x it, put it in\n\
             the project folder and run again."
        );
    };
    let mut cargo = Command::new(env!("CARGO"));
    cargo.current_dir(&root).args(["build", "--release", "--locked", "--package", "pibby-installer"]);
    run(&mut cargo)?;

    let app_dir = root.join("target/AppDir");
    if app_dir.exists() {
        fs::remove_dir_all(&app_dir)?;
    }
    let version = env!("CARGO_PKG_VERSION");
    let program = app_dir.join("usr/bin").join(APP);
    write(&program, fs::read(target_dir().join("release").join(APP))?)?;
    write(&app_dir.join(format!("{APP}.png")), pibby_core::pointers::icon().enlarged(8).to_png())?;
    write(
        &app_dir.join(format!("{APP}.desktop")),
        format!(
            "[Desktop Entry]\nType=Application\nName=Pibby Glitch Cursor Installer\n\
             Exec={APP}\nIcon={APP}\nCategories=Settings;DesktopSettings;\nTerminal=false\n\
             X-AppImage-Version={version}\n"
        ),
    )?;
    let executable = fs::Permissions::from_mode(0o755);
    fs::set_permissions(&program, executable)?;
    // What an AppImage starts: a link to the program is enough, it needs no setup
    std::os::unix::fs::symlink(format!("usr/bin/{APP}"), app_dir.join("AppRun"))?;

    let out = root.join(format!("dist/{APP}-x86_64.AppImage"));
    run(Command::new(tool).args([&app_dir, &out]).env("ARCH", "x86_64").env("VERSION", version))?;
    println!("\nBuilt {} (v{version})", out.display());
    Ok(())
}

#[cfg(unix)]
fn find_appimagetool(root: &Path) -> Option<PathBuf> {
    let in_path = std::env::var_os("PATH")
        .and_then(|path| std::env::split_paths(&path).map(|dir| dir.join("appimagetool")).find(|p| p.is_file()));
    in_path.or_else(|| {
        let name_fits = |p: &PathBuf| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("appimagetool") && name.ends_with(".AppImage")
        };
        fs::read_dir(root).ok()?.filter_map(|entry| Some(entry.ok()?.path())).find(name_fits)
    })
}
