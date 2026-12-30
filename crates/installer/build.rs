//! Draws the cursors and puts them, the icon and the version number into the app.

use std::path::{Path, PathBuf};
use std::{env, fs};

use pibby_core::pointers::Role;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=PIBBY_REQUIRE_ICON");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));

    // The system the app is built *for*; cfg!(windows) would be the one it is built *on*
    let payload = match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => {
            embed_resources(&out);
            windows_payload(&out)
        }
        Ok("linux") => linux_payload(&out),
        _ => String::new(), // src/backend/mod.rs explains the problem
    };
    write(&out.join("payload.rs"), payload.as_bytes());
}

fn write(path: &Path, data: &[u8]) {
    fs::write(path, data).unwrap_or_else(|e| panic!("writing {}: {e}", path.display()));
}

fn windows_payload(out: &Path) -> String {
    let files = Role::ALL.map(|role| {
        let name = pibby_core::windows::file_name(role);
        write(&out.join(&name), &pibby_core::windows::ani_file(role));
        format!("    (Role::{role:?}, include_bytes!({:?})),\n", out.join(name))
    });
    format!("pub const CURSORS: [(Role, &[u8]); {}] = [\n{}];\n", files.len(), files.concat())
}

fn linux_payload(out: &Path) -> String {
    let file = out.join("theme.tar.gz");
    write(&file, &pibby_core::linux::theme_tar_gz().expect("packing the theme in memory"));
    format!("pub const THEME_TAR_GZ: &[u8] = include_bytes!({file:?});\n")
}

#[cfg(not(windows))]
fn embed_resources(_out: &Path) {
    println!("cargo::warning=the icon and version are only added when building on Windows");
}

/// Icon, version (Properties -> Details) and manifest of the .exe.
#[cfg(windows)]
fn embed_resources(out: &Path) {
    let icon = out.join("icon.ico");
    let picture = pibby_core::pointers::icon();
    write(&icon, &pibby_core::windows::ico_file(&picture));

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(&icon.to_string_lossy())
        .set("FileDescription", "Pibby Glitch Cursor Installer")
        .set("ProductName", "Pibby Glitch Cursor")
        .set("InternalName", "PibbyGlitchCursorInstaller")
        .set("OriginalFilename", "PibbyGlitchCursorInstaller.exe")
        .set_manifest(MANIFEST);
    if let Err(e) = resource.compile() {
        // The windows-gnu toolchain comes without the tool for this. Fine while developing.
        let problem = format!("the .exe gets no icon and version number: {e}");
        assert!(env::var_os("PIBBY_REQUIRE_ICON").is_none(), "{problem}");
        println!("cargo::warning={problem}");
    }
}

/// `asInvoker`: never ask for admin rights, which Windows might otherwise do for an "Installer".
#[cfg(windows)]
const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;
