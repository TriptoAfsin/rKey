// SPDX-License-Identifier: GPL-3.0-or-later
//! rKey's shared model: the config file, shortcuts, clash checks, the WinHotKey
//! importer, window geometry and text templates.
//!
//! Pure Rust with no Win32 calls, so both `rkey.exe` (the daemon) and
//! `rkey-settings.exe` (the window) use it, and its tests run on any OS.

pub mod builtin;
pub mod config;
pub mod conflict;
pub mod geometry;
pub mod instance;
pub mod keys;
pub mod paths;
pub mod status;
pub mod template;
pub mod winhotkey;

pub use config::{Action, Config, Hotkey};
pub use keys::{Chord, Mods};
