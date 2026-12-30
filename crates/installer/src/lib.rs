//! Pibby Glitch Cursor installer: a small app to install, uninstall, back up and restore mouse
//! cursors on Windows and Linux.
//!
//! * Windows: installs the 17 `.ani` pointers per user (no admin), sets them in
//!   `HKCU\Control Panel\Cursors` and applies them immediately.
//! * Linux: installs the Xcursor theme to `~/.icons` and selects it for GNOME, Cinnamon, MATE,
//!   KDE Plasma, Xfce and plain X11 (`~/.icons/default`).
//!
//! Backups store the current cursor settings *and copies of the cursor files they use*, so they can
//! be restored even if the original cursor files were deleted later.
//!
//! Testing hooks (never needed by users):
//! * `PIBBY_TEST_ROOT`: use this folder instead of `%LOCALAPPDATA%` / `$HOME`
//! * `PIBBY_TEST_REGKEY`: use this HKCU key instead of `Control Panel\Cursors`
//! * `PIBBY_NO_APPLY`: don't broadcast cursor changes / run desktop commands

pub mod backend;
pub mod gui;

pub const APP_NAME: &str = "Pibby Glitch Cursor";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
