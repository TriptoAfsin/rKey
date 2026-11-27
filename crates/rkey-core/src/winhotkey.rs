// SPDX-License-Identifier: GPL-3.0-or-later
//! Importing WinHotKey 0.70's hotkeys.
//!
//! WinHotKey keeps them under `HKCU\Software\Brian Mathis\WinHotKey\Default`,
//! one subkey per hotkey. The subkey's name is the shortcut as a number: a
//! Delphi `ShortCut` (Shift 0x2000, Ctrl 0x4000, Alt 0x8000, plus the
//! virtual-key code) with 0x10000 added for the Windows key. Reading the
//! registry is the daemon's job; this module turns what it read into hotkeys.

use crate::config::{Action, Config, Hotkey, IfRunning, Show, TypeMethod, WindowOp};
use crate::keys::{Chord, Mods, key_name};

pub const REGISTRY_KEY: &str = r"Software\Brian Mathis\WinHotKey\Default";

/// One subkey, as read from the registry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// The subkey name, parsed as a number.
    pub code: u32,
    /// 0 application, 1 document, 2 folder, 3 text, 4 window.
    pub kind: u32,
    pub target: String,
    pub params: String,
    pub start: String,
    /// ShowWindow's numbers: 1 normal, 2 minimized, 3 maximized.
    pub show_mode: u32,
    pub description: String,
}

pub fn decode(code: u32) -> Option<Chord> {
    let vk = (code & 0xFF) as u16;
    key_name(vk)?;
    let mut mods = Mods::NONE;
    mods.set(Mods::SHIFT, code & 0x2000 != 0);
    mods.set(Mods::CTRL, code & 0x4000 != 0);
    mods.set(Mods::ALT, code & 0x8000 != 0);
    mods.set(Mods::WIN, code & 0x10000 != 0);
    Some(Chord::new(mods, vk))
}

pub fn encode(chord: Chord) -> u32 {
    let mut code = chord.vk as u32;
    if chord.mods.contains(Mods::SHIFT) {
        code |= 0x2000;
    }
    if chord.mods.contains(Mods::CTRL) {
        code |= 0x4000;
    }
    if chord.mods.contains(Mods::ALT) {
        code |= 0x8000;
    }
    if chord.mods.contains(Mods::WIN) {
        code |= 0x10000;
    }
    code
}

fn action_of(e: &Entry) -> Option<Action> {
    Some(match e.kind {
        0 => Action::Launch {
            path: e.target.clone(),
            args: e.params.clone(),
            start_in: e.start.clone(),
            show: match e.show_mode {
                2 | 6 | 7 => Show::Minimized,
                3 => Show::Maximized,
                _ => Show::Normal,
            },
            if_running: IfRunning::New,
            admin: false,
            place: None,
            custom: None,
        },
        1 => Action::OpenFile {
            path: e.target.clone(),
        },
        2 => Action::OpenFolder {
            path: e.target.clone(),
        },
        3 => Action::TypeText {
            text: e.target.clone(),
            method: TypeMethod::Keys,
        },
        // WinHotKey stores which window action in a value not yet seen in the
        // wild; maximize is its first choice, and the user can change it.
        4 => Action::Window {
            op: WindowOp::Maximize,
            custom: None,
        },
        _ => return None,
    })
}

#[derive(Debug, Default)]
pub struct ImportReport {
    pub added: Vec<String>,
    /// Shortcut already in the config.
    pub skipped_existing: Vec<String>,
    /// WinHotKey's shortcut to its own settings, which means nothing once you
    /// switch; rKey has its own (Win+Ctrl+F11 by default).
    pub skipped_winhotkey_itself: Vec<String>,
    /// Entries rKey couldn't read, with why.
    pub skipped_unreadable: Vec<String>,
}

/// Adds WinHotKey's entries to `cfg`, skipping shortcuts it already has.
pub fn import(cfg: &mut Config, entries: &[Entry]) -> ImportReport {
    let mut report = ImportReport::default();
    for e in entries {
        let Some(keys) = decode(e.code) else {
            report
                .skipped_unreadable
                .push(format!("{} (unknown key code {})", e.target, e.code));
            continue;
        };
        let target = e.target.to_ascii_lowercase();
        if target.ends_with("winhotkeycfg.exe") || target.ends_with("winhotkey.exe") {
            report.skipped_winhotkey_itself.push(keys.to_string());
            continue;
        }
        if cfg.hotkeys.iter().any(|h| h.keys == keys) || cfg.settings.settings_hotkey == Some(keys)
        {
            report.skipped_existing.push(keys.to_string());
            continue;
        }
        let Some(action) = action_of(e) else {
            report
                .skipped_unreadable
                .push(format!("{keys} (unknown action type {})", e.kind));
            continue;
        };
        let name = e.description.trim().to_string();
        let id_base = if name.is_empty() {
            action.default_name()
        } else {
            name.clone()
        };
        let id = cfg.new_id(&id_base);
        cfg.hotkeys.push(Hotkey {
            id,
            keys,
            name,
            enabled: true,
            only_in: vec![],
            action,
        });
        report.added.push(keys.to_string());
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_real_codes() {
        // From a real WinHotKey install (AGENTS.md).
        assert_eq!(decode(16453).unwrap().to_string(), "Ctrl+E");
        assert_eq!(decode(82042).unwrap().to_string(), "Win+Ctrl+F11");
        assert_eq!(
            decode(0x10000 | 0x2000 | 0x4D).unwrap().to_string(),
            "Win+Shift+M"
        );
        assert_eq!(decode(0xFF), None);
        for code in [16453, 82042, 0x1A000 | 0x41] {
            assert_eq!(encode(decode(code).unwrap()), code);
        }
    }

    #[test]
    fn imports_and_skips_what_exists() {
        let entries = vec![
            Entry {
                code: 16453,
                kind: 0,
                target: r"C:\Program Files\Everything\Everything.exe".into(),
                start: r"C:\Program Files\Everything".into(),
                show_mode: 1,
                ..Default::default()
            },
            Entry {
                code: 82042,
                kind: 0,
                target: r"C:\Program Files (x86)\WinHotKey\WinHotKeyCfg.exe".into(),
                description: "WinHotKey Configuration".into(),
                show_mode: 1,
                ..Default::default()
            },
            Entry {
                code: 82042 | 0x8000,
                kind: 9,
                ..Default::default()
            },
        ];
        let mut cfg = Config::default();
        let r = import(&mut cfg, &entries);
        assert_eq!(r.added, vec!["Ctrl+E"]);
        assert_eq!(r.skipped_winhotkey_itself, vec!["Win+Ctrl+F11"]);
        assert_eq!(r.skipped_unreadable.len(), 1);
        assert_eq!(cfg.hotkeys[0].id, "everything");
        let again = import(&mut cfg, &entries[..2]);
        assert_eq!(again.skipped_existing.len(), 1);
        assert_eq!(cfg.hotkeys.len(), 1);
    }
}
