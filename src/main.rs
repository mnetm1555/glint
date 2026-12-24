#![cfg_attr(windows, windows_subsystem = "windows")]
mod access;
mod cli;
mod core;
mod eggs;
mod jobs;
mod skin;
#[cfg(target_os = "macos")]
mod ui;
#[cfg(not(target_os = "macos"))]
#[path = "desktop/mod.rs"]
mod ui;

use std::{sync::OnceLock, time::Instant};
pub static START: OnceLock<Instant> = OnceLock::new();

fn main() {
    START.get_or_init(Instant::now);
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().any(|a| a == "--launch") {
        return ui::run();
    }
    // A program with a window has no console of its own on Windows, so use the one it was started from.
    #[cfg(windows)]
    unsafe { windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS); }
    if let Err(e) = cli::run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
