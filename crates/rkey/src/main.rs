// SPDX-License-Identifier: GPL-3.0-or-later
//! `rkey.exe`: with no arguments, the hotkey daemon (tray icon, hotkeys,
//! actions). With arguments, a small command line for people and scripts.
//!
//! This program runs all day, so it stays tiny: Win32 through `windows-sys`,
//! no UI framework, no async runtime (AGENTS.md, "The one rule").

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod cli;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["--supervised"] {
        // --supervised: the rKey service started this copy (win/service.rs).
        win::daemon::run(!args.is_empty());
    } else {
        std::process::exit(cli::run(&args));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rKey runs on Windows only.");
    std::process::exit(1);
}
