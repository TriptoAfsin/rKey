// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows 11's own Win shortcuts, shown read-only in the list and used by the
//! clash check.

use crate::keys::Chord;

/// Shortcut and what Windows does with it.
pub const BUILTIN: &[(&str, &str)] = &[
    ("Win+A", "Quick settings"),
    ("Win+B", "Focus the notification area"),
    ("Win+C", "Copilot"),
    ("Win+D", "Hide or show the desktop"),
    ("Win+E", "File Explorer"),
    ("Win+F", "Feedback Hub"),
    ("Win+G", "Game Bar"),
    ("Win+H", "Voice typing"),
    ("Win+I", "Settings"),
    ("Win+K", "Cast"),
    ("Win+L", "Lock your PC or switch users"),
    ("Win+M", "Minimize all windows"),
    ("Win+N", "Notifications and calendar"),
    ("Win+P", "Project to a second screen"),
    ("Win+Q", "Search"),
    ("Win+R", "Run"),
    ("Win+S", "Search"),
    ("Win+T", "Cycle through taskbar apps"),
    ("Win+U", "Accessibility settings"),
    ("Win+V", "Clipboard history"),
    ("Win+W", "Widgets"),
    ("Win+X", "Quick link menu"),
    ("Win+Z", "Snap layouts"),
    ("Win+.", "Emoji panel"),
    ("Win+Tab", "Task view"),
    ("Win+Pause", "System information"),
    ("Win+Home", "Minimize all but the active window"),
    ("Win+Up", "Maximize"),
    ("Win+Down", "Minimize or restore"),
    ("Win+Left", "Snap left"),
    ("Win+Right", "Snap right"),
    ("Win+PrintScreen", "Save a screenshot"),
    ("Win+Shift+M", "Restore windows minimized by Win+M"),
    ("Win+Shift+S", "Snipping Tool"),
    ("Win+Shift+Left", "Move to the left monitor"),
    ("Win+Shift+Right", "Move to the right monitor"),
    ("Win+Ctrl+D", "New virtual desktop"),
    ("Win+Ctrl+F4", "Close this virtual desktop"),
    ("Win+Ctrl+Left", "Previous virtual desktop"),
    ("Win+Ctrl+Right", "Next virtual desktop"),
    ("Win+Ctrl+F", "Find computers"),
    ("Win+Ctrl+Enter", "Narrator"),
    ("Win+Alt+B", "HDR on or off"),
    ("Win+Alt+D", "Date and time"),
    ("Win+Alt+R", "Record (Game Bar)"),
    ("Win+Alt+PrintScreen", "Screenshot (Game Bar)"),
    ("Win+Alt+G", "Record what just happened (Game Bar)"),
    ("Win+Alt+T", "Show the recording timer (Game Bar)"),
    ("Win+Alt+K", "Mute the microphone in calls"),
    ("Win+Alt+1", "Jump list of taskbar app 1"),
    ("Win+Alt+2", "Jump list of taskbar app 2"),
    ("Win+Alt+3", "Jump list of taskbar app 3"),
    ("Win+Alt+4", "Jump list of taskbar app 4"),
    ("Win+Alt+5", "Jump list of taskbar app 5"),
    ("Win+Alt+Up", "Snap to the top"),
    ("Win+Alt+Down", "Snap to the bottom"),
    ("Win+1", "Taskbar app 1"),
    ("Win+2", "Taskbar app 2"),
    ("Win+3", "Taskbar app 3"),
    ("Win+4", "Taskbar app 4"),
    ("Win+5", "Taskbar app 5"),
];

/// Shortcuts Windows never lets another program have.
pub const RESERVED: &[(&str, &str)] = &[
    ("Win+L", "locks the PC"),
    ("Ctrl+Alt+Delete", "opens the security screen"),
    ("Ctrl+Shift+Esc", "opens Task Manager"),
];

pub struct Builtin {
    pub chord: Chord,
    pub name: &'static str,
}

pub fn builtins() -> Vec<Builtin> {
    BUILTIN
        .iter()
        .map(|(k, name)| Builtin {
            chord: k.parse().expect("built-in shortcut parses"),
            name,
        })
        .collect()
}

pub fn builtin_name(chord: Chord) -> Option<&'static str> {
    BUILTIN
        .iter()
        .find(|(k, _)| k.parse::<Chord>().ok() == Some(chord))
        .map(|(_, n)| *n)
}

pub fn reserved(chord: Chord) -> Option<&'static str> {
    RESERVED
        .iter()
        .find(|(k, _)| k.parse::<Chord>().ok() == Some(chord))
        .map(|(_, n)| *n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_parse_and_none_repeat() {
        let all = builtins();
        assert_eq!(all.len(), BUILTIN.len());
        let mut seen = std::collections::HashSet::new();
        for b in &all {
            assert!(seen.insert(b.chord), "{} twice", b.chord);
        }
        for (k, _) in RESERVED {
            k.parse::<Chord>().unwrap();
        }
    }
}
