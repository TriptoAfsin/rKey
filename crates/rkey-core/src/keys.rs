// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcuts: modifier keys plus one key, written like `Win+Ctrl+F11`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Modifier keys, as a small bit set.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Mods(u8);

impl Mods {
    pub const NONE: Mods = Mods(0);
    pub const WIN: Mods = Mods(1);
    pub const CTRL: Mods = Mods(2);
    pub const ALT: Mods = Mods(4);
    pub const SHIFT: Mods = Mods(8);

    /// In the order rKey always shows them.
    pub const ORDER: [(Mods, &'static str); 4] = [
        (Mods::WIN, "Win"),
        (Mods::CTRL, "Ctrl"),
        (Mods::ALT, "Alt"),
        (Mods::SHIFT, "Shift"),
    ];

    /// From the bit values above (Win 1, Ctrl 2, Alt 4, Shift 8).
    pub const fn from_bits(bits: u8) -> Mods {
        Mods(bits & 0xF)
    }

    pub const fn contains(self, other: Mods) -> bool {
        self.0 & other.0 == other.0 && other.0 != 0
    }
    pub fn insert(&mut self, other: Mods) {
        self.0 |= other.0;
    }
    pub fn remove(&mut self, other: Mods) {
        self.0 &= !other.0;
    }
    pub fn set(&mut self, other: Mods, on: bool) {
        if on {
            self.insert(other)
        } else {
            self.remove(other)
        }
    }
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
    /// The `fsModifiers` value `RegisterHotKey` wants (MOD_ALT 1, MOD_CONTROL 2,
    /// MOD_SHIFT 4, MOD_WIN 8), without MOD_NOREPEAT.
    pub const fn win32(self) -> u32 {
        let mut m = 0;
        if self.0 & Mods::ALT.0 != 0 {
            m |= 0x1;
        }
        if self.0 & Mods::CTRL.0 != 0 {
            m |= 0x2;
        }
        if self.0 & Mods::SHIFT.0 != 0 {
            m |= 0x4;
        }
        if self.0 & Mods::WIN.0 != 0 {
            m |= 0x8;
        }
        m
    }
}

impl std::ops::BitOr for Mods {
    type Output = Mods;
    fn bitor(self, rhs: Mods) -> Mods {
        Mods(self.0 | rhs.0)
    }
}

/// Every key a shortcut can end with: its name in the config and its Windows
/// virtual-key code. The first name for a code is the one rKey writes.
pub const KEYS: &[(&str, u16)] = &[
    ("A", 0x41),
    ("B", 0x42),
    ("C", 0x43),
    ("D", 0x44),
    ("E", 0x45),
    ("F", 0x46),
    ("G", 0x47),
    ("H", 0x48),
    ("I", 0x49),
    ("J", 0x4A),
    ("K", 0x4B),
    ("L", 0x4C),
    ("M", 0x4D),
    ("N", 0x4E),
    ("O", 0x4F),
    ("P", 0x50),
    ("Q", 0x51),
    ("R", 0x52),
    ("S", 0x53),
    ("T", 0x54),
    ("U", 0x55),
    ("V", 0x56),
    ("W", 0x57),
    ("X", 0x58),
    ("Y", 0x59),
    ("Z", 0x5A),
    ("0", 0x30),
    ("1", 0x31),
    ("2", 0x32),
    ("3", 0x33),
    ("4", 0x34),
    ("5", 0x35),
    ("6", 0x36),
    ("7", 0x37),
    ("8", 0x38),
    ("9", 0x39),
    ("F1", 0x70),
    ("F2", 0x71),
    ("F3", 0x72),
    ("F4", 0x73),
    ("F5", 0x74),
    ("F6", 0x75),
    ("F7", 0x76),
    ("F8", 0x77),
    ("F9", 0x78),
    ("F10", 0x79),
    ("F11", 0x7A),
    ("F12", 0x7B),
    ("F13", 0x7C),
    ("F14", 0x7D),
    ("F15", 0x7E),
    ("F16", 0x7F),
    ("F17", 0x80),
    ("F18", 0x81),
    ("F19", 0x82),
    ("F20", 0x83),
    ("F21", 0x84),
    ("F22", 0x85),
    ("F23", 0x86),
    ("F24", 0x87),
    ("Space", 0x20),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Esc", 0x1B),
    ("Backspace", 0x08),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Pause", 0x13),
    ("PrintScreen", 0x2C),
    ("ScrollLock", 0x91),
    ("CapsLock", 0x14),
    ("Num0", 0x60),
    ("Num1", 0x61),
    ("Num2", 0x62),
    ("Num3", 0x63),
    ("Num4", 0x64),
    ("Num5", 0x65),
    ("Num6", 0x66),
    ("Num7", 0x67),
    ("Num8", 0x68),
    ("Num9", 0x69),
    ("NumMultiply", 0x6A),
    ("NumAdd", 0x6B),
    ("NumSubtract", 0x6D),
    ("NumDecimal", 0x6E),
    ("NumDivide", 0x6F),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
    ("VolumeMute", 0xAD),
    ("VolumeDown", 0xAE),
    ("VolumeUp", 0xAF),
    ("MediaNext", 0xB0),
    ("MediaPrevious", 0xB1),
    ("MediaStop", 0xB2),
    ("MediaPlayPause", 0xB3),
    ("Apps", 0x5D),
    ("Sleep", 0x5F),
];

/// Other spellings people type or other tools write.
const ALIASES: &[(&str, &str)] = &[
    ("escape", "Esc"),
    ("return", "Enter"),
    ("del", "Delete"),
    ("ins", "Insert"),
    ("pgup", "PageUp"),
    ("pgdn", "PageDown"),
    ("pagedn", "PageDown"),
    ("prtsc", "PrintScreen"),
    ("printscr", "PrintScreen"),
    ("break", "Pause"),
    ("spacebar", "Space"),
    ("arrowleft", "Left"),
    ("arrowright", "Right"),
    ("arrowup", "Up"),
    ("arrowdown", "Down"),
    ("minus", "-"),
    ("equals", "="),
    ("comma", ","),
    ("period", "."),
    ("slash", "/"),
    ("semicolon", ";"),
    ("backslash", "\\"),
    ("quote", "'"),
    ("backquote", "`"),
    ("grave", "`"),
    ("menu", "Apps"),
    ("mute", "VolumeMute"),
    ("playpause", "MediaPlayPause"),
];

/// The config name of a virtual-key code.
pub fn key_name(vk: u16) -> Option<&'static str> {
    KEYS.iter()
        .find(|(_, code)| *code == vk)
        .map(|(name, _)| *name)
}

/// The virtual-key code for a key name, ignoring case and allowing aliases.
pub fn key_from_name(name: &str) -> Option<u16> {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let canonical = ALIASES
        .iter()
        .find(|(alias, _)| *alias == lower)
        .map(|(_, real)| real.to_ascii_lowercase())
        .unwrap_or(lower);
    KEYS.iter()
        .find(|(n, _)| n.to_ascii_lowercase() == canonical)
        .map(|(_, code)| *code)
}

fn mod_from_name(name: &str) -> Option<Mods> {
    match name.trim().to_ascii_lowercase().as_str() {
        "win" | "windows" | "super" | "meta" | "cmd" => Some(Mods::WIN),
        "ctrl" | "control" | "ctl" => Some(Mods::CTRL),
        "alt" | "option" => Some(Mods::ALT),
        "shift" => Some(Mods::SHIFT),
        _ => None,
    }
}

/// A shortcut: modifier keys plus one key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Chord {
    pub mods: Mods,
    pub vk: u16,
}

impl Chord {
    pub const fn new(mods: Mods, vk: u16) -> Chord {
        Chord { mods, vk }
    }
    pub fn key_name(&self) -> &'static str {
        key_name(self.vk).unwrap_or("?")
    }
    /// The parts in display order, e.g. `["Win", "Ctrl", "F11"]`.
    pub fn parts(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Mods::ORDER
            .iter()
            .filter(|(m, _)| self.mods.contains(*m))
            .map(|(_, n)| *n)
            .collect();
        out.push(self.key_name());
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordError {
    Empty,
    UnknownKey(String),
    NoKey,
    TwoKeys,
}

impl fmt::Display for ChordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChordError::Empty => write!(f, "the shortcut is empty"),
            ChordError::UnknownKey(k) => write!(f, "rKey doesn't know the key \"{k}\""),
            ChordError::NoKey => write!(f, "the shortcut needs a key after the modifiers"),
            ChordError::TwoKeys => {
                write!(f, "a shortcut can have only one key after the modifiers")
            }
        }
    }
}

impl std::error::Error for ChordError {}

impl FromStr for Chord {
    type Err = ChordError;

    fn from_str(s: &str) -> Result<Chord, ChordError> {
        let s = s.trim();
        if s.is_empty() {
            return Err(ChordError::Empty);
        }
        // "Ctrl++" means Ctrl and the + key; rKey writes that key as "=" with
        // Shift, so only the plain split is needed.
        let mut mods = Mods::NONE;
        let mut key = None;
        for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
            if let Some(m) = mod_from_name(part) {
                mods.insert(m);
            } else if let Some(vk) = key_from_name(part) {
                if key.replace(vk).is_some() {
                    return Err(ChordError::TwoKeys);
                }
            } else {
                return Err(ChordError::UnknownKey(part.to_string()));
            }
        }
        key.map(|vk| Chord { mods, vk }).ok_or(ChordError::NoKey)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.parts().join("+"))
    }
}

impl Serialize for Chord {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Chord {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Chord, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_in_order() {
        let c: Chord = "shift+ctrl+win+f11".parse().unwrap();
        assert_eq!(c.to_string(), "Win+Ctrl+Shift+F11");
        assert_eq!(c.mods.win32(), 0x2 | 0x4 | 0x8);
        assert_eq!(c.vk, 0x7A);
    }

    #[test]
    fn aliases_and_symbols() {
        assert_eq!(
            "Ctrl+Escape".parse::<Chord>().unwrap().to_string(),
            "Ctrl+Esc"
        );
        assert_eq!(
            "Win+Alt+arrowleft".parse::<Chord>().unwrap().to_string(),
            "Win+Alt+Left"
        );
        assert_eq!("Win+.".parse::<Chord>().unwrap().vk, 0xBE);
        assert_eq!("Windows+E".parse::<Chord>().unwrap().to_string(), "Win+E");
    }

    #[test]
    fn errors() {
        assert_eq!("".parse::<Chord>(), Err(ChordError::Empty));
        assert_eq!("Ctrl+Alt".parse::<Chord>(), Err(ChordError::NoKey));
        assert_eq!("Ctrl+A+B".parse::<Chord>(), Err(ChordError::TwoKeys));
        assert!(matches!(
            "Ctrl+Banana".parse::<Chord>(),
            Err(ChordError::UnknownKey(_))
        ));
    }

    #[test]
    fn every_key_round_trips() {
        for (name, vk) in KEYS {
            let c: Chord = format!("Ctrl+{name}").parse().unwrap();
            assert_eq!(c.vk, *vk, "{name}");
            assert_eq!(c.key_name(), key_name(*vk).unwrap());
        }
    }

    #[test]
    fn no_modifier_is_allowed_to_parse() {
        // The clash check, not the parser, warns about this.
        assert_eq!("F13".parse::<Chord>().unwrap().mods, Mods::NONE);
    }
}
