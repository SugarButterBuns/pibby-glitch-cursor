// No console window behind the app on Windows
#![windows_subsystem = "windows"]

use anyhow::Result;
use pibby_installer::backend::System;
use pibby_installer::{APP_NAME, gui};

fn main() {
    if let Err(error) = run() {
        show_error(&format!("Something went wrong:\n\n{error:#}"));
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let system = System::from_env()?;
    let snapshot = system.snapshot()?;
    // eframe's error type can't be sent between threads, so only its text is passed on
    gui::run(system, snapshot).map_err(|e| anyhow::anyhow!("The window can't be opened: {e}"))
}

/// For errors that keep the app's own window from opening.
#[cfg(windows)]
fn show_error(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(APP_NAME));
    // SAFETY: both texts end in a zero and live until the call returns; no owner window is fine.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

#[cfg(not(windows))]
fn show_error(text: &str) {
    eprintln!("{APP_NAME}: {text}");
}
