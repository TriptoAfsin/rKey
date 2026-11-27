// SPDX-License-Identifier: GPL-3.0-or-later
//! rKey's end-to-end tests. They drive the real `rkey.exe` and
//! `rkey-settings.exe` in an isolated instance (`RKEY_INSTANCE`, a portable
//! folder in %TEMP%), so they run beside a real rKey without touching it.
//!
//!   cargo build --release -p rkey -p rkey-settings --features rkey-settings/e2e
//!   cargo run -p rkey-e2e -- [--bin-dir target\release] [--only A,C] [--real-input] [--keep]
//!
//! Flows (AGENTS.md, "End-to-end tests"):
//!   A  daemon        start, status, single instance, reload, broken config,
//!                    pause/resume, taken shortcuts, quit
//!   B  actions       real key presses: hidden command, typed text, window
//!                    snapping (needs --real-input: it presses keys and moves
//!                    a test window, so don't type meanwhile)
//!   C  command line  version, check, list, WinHotKey import, export, exit codes
//!   D  window        the settings window through its e2e automation channel:
//!                    create, clash, toggle, remove/undo, view, theme, position,
//!                    title-bar drag (needs an `e2e` build of rkey-settings)
//!   E  store         the MSIX package builds (needs the Windows SDK)
//!
//! Exit code 0 when every flow that ran passed.

#[cfg(windows)]
mod flows;
#[cfg(windows)]
mod harness;

#[cfg(windows)]
fn main() {
    std::process::exit(flows::run(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rkey-e2e runs on Windows only.");
}
