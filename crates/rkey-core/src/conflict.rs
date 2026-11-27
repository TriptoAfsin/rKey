// SPDX-License-Identifier: GPL-3.0-or-later
//! The clash check the editor runs as you type, and the list shows as a
//! warning sign (DESIGN.md, "Verdict line").

use crate::builtin::{builtin_name, reserved};
use crate::config::{Config, Hotkey};
use crate::keys::{Chord, Mods};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Nothing to say yet.
    None,
    Ok,
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No key chosen yet.
    NeedsKey,
    Free,
    /// Another of your hotkeys has the same keys.
    Duplicate {
        id: String,
        name: String,
    },
    /// Windows uses it; rKey takes it over while it runs.
    Builtin(&'static str),
    /// Works, but other apps may use it too.
    NoWin,
    /// Would fire while typing.
    NoModifier,
    /// Windows never gives it up.
    Reserved(&'static str),
    /// Another program holds it (from the daemon's live `RegisterHotKey`).
    TakenElsewhere,
}

impl Verdict {
    pub fn level(&self) -> Level {
        match self {
            Verdict::NeedsKey => Level::None,
            Verdict::Free => Level::Ok,
            Verdict::Duplicate { .. } | Verdict::Builtin(_) | Verdict::NoWin => Level::Warn,
            Verdict::NoModifier | Verdict::Reserved(_) | Verdict::TakenElsewhere => Level::Bad,
        }
    }

    /// Whether the list marks the row with a warning sign. A missing Windows
    /// key is a hint for the editor only.
    pub fn flags_row(&self) -> bool {
        !matches!(self, Verdict::NeedsKey | Verdict::Free | Verdict::NoWin)
    }

    /// Whether Save is allowed.
    pub fn can_save(&self) -> bool {
        !matches!(self, Verdict::NeedsKey | Verdict::Reserved(_))
    }

    pub fn message(&self) -> String {
        match self {
            Verdict::NeedsKey => "Press the keys you want, or tick them below.".into(),
            Verdict::Free => "Free".into(),
            Verdict::Duplicate { name, .. } => {
                format!("Already used by {name}. Only one of them can work.")
            }
            Verdict::Builtin(what) => format!("Windows uses this for {what}. rKey will take it over."),
            Verdict::NoWin => "No Windows key: other apps may use this shortcut too.".into(),
            Verdict::NoModifier => "No modifier: this key would fire while you type.".into(),
            Verdict::Reserved(what) => format!("Windows keeps this one: it {what}. Pick another."),
            Verdict::TakenElsewhere => {
                "Another program holds this shortcut, so it can't work. Pick another or close that program."
                    .into()
            }
        }
    }
}

fn scopes_overlap(a: &[String], b: &[String]) -> bool {
    if a.is_empty() || b.is_empty() {
        return true;
    }
    a.iter()
        .any(|x| b.iter().any(|y| x.eq_ignore_ascii_case(y)))
}

/// Checks a shortcut being edited. `self_id` is the hotkey being edited, so it
/// doesn't clash with itself; `only_in` is its app scope.
pub fn check(
    chord: Option<Chord>,
    only_in: &[String],
    cfg: &Config,
    self_id: Option<&str>,
) -> Verdict {
    let Some(chord) = chord else {
        return Verdict::NeedsKey;
    };
    if let Some(what) = reserved(chord) {
        return Verdict::Reserved(what);
    }
    if chord.mods.is_empty() {
        return Verdict::NoModifier;
    }
    if cfg.settings.settings_hotkey == Some(chord) {
        return Verdict::Duplicate {
            id: String::new(),
            name: "Open rKey (Settings › Hotkeys)".into(),
        };
    }
    if let Some(other) = cfg.hotkeys.iter().find(|h| {
        Some(h.id.as_str()) != self_id
            && h.enabled
            && h.keys == chord
            && scopes_overlap(&h.only_in, only_in)
    }) {
        return Verdict::Duplicate {
            id: other.id.clone(),
            name: other.display_name(),
        };
    }
    if let Some(what) = builtin_name(chord) {
        return Verdict::Builtin(what);
    }
    if !chord.mods.contains(Mods::WIN) {
        return Verdict::NoWin;
    }
    Verdict::Free
}

/// The verdict for a saved hotkey, for its row in the list.
pub fn check_saved(h: &Hotkey, cfg: &Config) -> Verdict {
    check(Some(h.keys), &h.only_in, cfg, Some(&h.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Action;

    fn hk(id: &str, keys: &str) -> Hotkey {
        Hotkey {
            id: id.into(),
            keys: keys.parse().unwrap(),
            name: String::new(),
            enabled: true,
            only_in: vec![],
            action: Action::Desktop,
        }
    }
    fn c(s: &str) -> Option<Chord> {
        Some(s.parse().unwrap())
    }

    #[test]
    fn verdicts() {
        let mut cfg = Config::default();
        cfg.hotkeys.push(hk("a", "Win+Alt+C"));
        assert_eq!(check(None, &[], &cfg, None), Verdict::NeedsKey);
        assert_eq!(check(c("Win+Alt+Q"), &[], &cfg, None), Verdict::Free);
        assert!(matches!(
            check(c("Win+Alt+C"), &[], &cfg, None),
            Verdict::Duplicate { .. }
        ));
        assert_eq!(check(c("Win+Alt+C"), &[], &cfg, Some("a")), Verdict::Free);
        assert_eq!(
            check(c("Win+F"), &[], &cfg, None),
            Verdict::Builtin("Feedback Hub")
        );
        assert_eq!(check(c("Ctrl+E"), &[], &cfg, None), Verdict::NoWin);
        assert_eq!(check(c("F13"), &[], &cfg, None), Verdict::NoModifier);
        assert!(matches!(
            check(c("Win+L"), &[], &cfg, None),
            Verdict::Reserved(_)
        ));
        assert!(!check(c("Win+L"), &[], &cfg, None).can_save());
        // rKey's own "open settings" shortcut.
        assert!(matches!(
            check(c("Win+Ctrl+F11"), &[], &cfg, None),
            Verdict::Duplicate { .. }
        ));
    }

    #[test]
    fn app_scoped_hotkeys_only_clash_when_their_apps_overlap() {
        let mut cfg = Config::default();
        let mut a = hk("a", "Win+Alt+J");
        a.only_in = vec!["code.exe".into()];
        cfg.hotkeys.push(a);
        assert_eq!(
            check(c("Win+Alt+J"), &["chrome.exe".into()], &cfg, None),
            Verdict::Free
        );
        assert!(matches!(
            check(c("Win+Alt+J"), &["Code.exe".into()], &cfg, None),
            Verdict::Duplicate { .. }
        ));
        assert!(matches!(
            check(c("Win+Alt+J"), &[], &cfg, None),
            Verdict::Duplicate { .. }
        ));
    }

    #[test]
    fn disabled_hotkeys_do_not_clash() {
        let mut cfg = Config::default();
        let mut a = hk("a", "Win+Alt+J");
        a.enabled = false;
        cfg.hotkeys.push(a);
        assert_eq!(check(c("Win+Alt+J"), &[], &cfg, None), Verdict::Free);
    }
}
