// SPDX-License-Identifier: GPL-3.0-or-later
//! The config file, `config.toml`. See `tools/bench-config.toml` for an example.

use serde::{Deserialize, Serialize};

use crate::keys::Chord;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Config {
    #[serde(default = "version_one")]
    pub version: u32,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default, rename = "hotkey")]
    pub hotkeys: Vec<Hotkey>,
}

fn version_one() -> u32 {
    CONFIG_VERSION
}
fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_false(b: &bool) -> bool {
    !*b
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: CONFIG_VERSION,
            settings: Settings::default(),
            hotkeys: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    #[serde(default)]
    pub theme: ThemeMode,
    /// List Windows' own Win shortcuts, read-only.
    #[serde(default = "yes")]
    pub show_builtin: bool,
    /// Opens the settings window from anywhere. Win+Ctrl+F11 like WinHotKey.
    #[serde(default = "default_settings_hotkey")]
    pub settings_hotkey: Option<Chord>,
    #[serde(default = "yes")]
    pub animations: bool,
    /// "windows" (Windows' accent colour) or a colour as "#RRGGBB".
    #[serde(default = "default_accent")]
    pub accent: String,
    /// The whole window's size, in percent (90 to 125).
    #[serde(default = "hundred")]
    pub ui_scale: u32,
    #[serde(default)]
    pub text_size: TextSize,
    /// A tray notification when the window closes, saying rKey keeps running.
    #[serde(default = "yes")]
    pub close_notice: bool,
}

fn default_settings_hotkey() -> Option<Chord> {
    "Win+Ctrl+F11".parse().ok()
}
fn default_accent() -> String {
    "windows".into()
}
fn hundred() -> u32 {
    100
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    Small,
    #[default]
    Default,
    Large,
}

impl TextSize {
    pub fn factor(self) -> f32 {
        match self {
            TextSize::Small => 0.92,
            TextSize::Default => 1.0,
            TextSize::Large => 1.12,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeMode::System,
            show_builtin: true,
            settings_hotkey: default_settings_hotkey(),
            animations: true,
            accent: default_accent(),
            ui_scale: 100,
            text_size: TextSize::Default,
            close_notice: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Hotkey {
    pub id: String,
    pub keys: Chord,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// Exe names (`chrome.exe`). Empty means every app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_in: Vec<String>,
    pub action: Action,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Launch {
        path: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        args: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        start_in: String,
        #[serde(default, skip_serializing_if = "Show::is_normal")]
        show: Show,
        #[serde(default, skip_serializing_if = "IfRunning::is_new")]
        if_running: IfRunning,
        #[serde(default, skip_serializing_if = "is_false")]
        admin: bool,
        /// Where the new window goes once it appears.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<WindowOp>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        custom: Option<CustomRect>,
    },
    OpenFile {
        path: String,
    },
    OpenFolder {
        path: String,
    },
    OpenUrl {
        url: String,
    },
    TypeText {
        text: String,
        #[serde(default)]
        method: TypeMethod,
    },
    Window {
        op: WindowOp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        custom: Option<CustomRect>,
    },
    Run {
        command: String,
        #[serde(default, skip_serializing_if = "is_false")]
        hidden: bool,
    },
    Media {
        op: MediaOp,
    },
    Desktop,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    #[default]
    Normal,
    Minimized,
    Maximized,
}
impl Show {
    fn is_normal(&self) -> bool {
        *self == Show::Normal
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum IfRunning {
    /// Start another copy, like WinHotKey always did.
    #[default]
    New,
    /// Bring the running copy to the front instead.
    Switch,
}
impl IfRunning {
    fn is_new(&self) -> bool {
        *self == IfRunning::New
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TypeMethod {
    /// Key by key, like WinHotKey.
    #[default]
    Keys,
    /// Through the clipboard, then Ctrl+V. Faster, and works with emoji.
    Paste,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum WindowOp {
    Maximize,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    NextMonitor,
    ToggleMaximize,
    Restore,
    Minimize,
    OnTop,
    Close,
    Custom,
}

impl WindowOp {
    pub const ALL: [WindowOp; 17] = [
        WindowOp::Maximize,
        WindowOp::Left,
        WindowOp::Right,
        WindowOp::Top,
        WindowOp::Bottom,
        WindowOp::TopLeft,
        WindowOp::TopRight,
        WindowOp::BottomLeft,
        WindowOp::BottomRight,
        WindowOp::Center,
        WindowOp::NextMonitor,
        WindowOp::ToggleMaximize,
        WindowOp::Restore,
        WindowOp::Minimize,
        WindowOp::OnTop,
        WindowOp::Close,
        WindowOp::Custom,
    ];
    /// Where a launched app's window can be placed.
    pub const PLACES: [WindowOp; 5] = [
        WindowOp::Left,
        WindowOp::Right,
        WindowOp::Center,
        WindowOp::Maximize,
        WindowOp::Custom,
    ];

    /// The full name, for the list and tooltips.
    pub fn label(self) -> &'static str {
        match self {
            WindowOp::Maximize => "Maximize",
            WindowOp::Left => "Left half",
            WindowOp::Right => "Right half",
            WindowOp::Top => "Top half",
            WindowOp::Bottom => "Bottom half",
            WindowOp::TopLeft => "Top-left quarter",
            WindowOp::TopRight => "Top-right quarter",
            WindowOp::BottomLeft => "Bottom-left quarter",
            WindowOp::BottomRight => "Bottom-right quarter",
            WindowOp::Center => "Center on the screen",
            WindowOp::NextMonitor => "Move to the next monitor",
            WindowOp::ToggleMaximize => "Toggle maximize and original size",
            WindowOp::Restore => "Restore to its original size",
            WindowOp::Minimize => "Minimize to the taskbar",
            WindowOp::OnTop => "Keep on top (toggle)",
            WindowOp::Close => "Close the window",
            WindowOp::Custom => "Custom position",
        }
    }
    /// The short name under a tile.
    pub fn short(self) -> &'static str {
        match self {
            WindowOp::TopLeft => "Top left",
            WindowOp::TopRight => "Top right",
            WindowOp::BottomLeft => "Bottom left",
            WindowOp::BottomRight => "Bottom right",
            WindowOp::Center => "Center",
            WindowOp::NextMonitor => "Next monitor",
            WindowOp::ToggleMaximize => "Toggle maximize",
            WindowOp::Restore => "Restore",
            WindowOp::Minimize => "Minimize",
            WindowOp::OnTop => "Keep on top",
            WindowOp::Close => "Close",
            WindowOp::Custom => "Custom",
            other => other.label(),
        }
    }
}

/// A window position captured from a real window: offset from the top-left of
/// its monitor's work area, and its size, in pixels at `dpi`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default = "dpi_96")]
    pub dpi: u32,
}
fn dpi_96() -> u32 {
    96
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaOp {
    Mute,
    VolumeUp,
    VolumeDown,
    PlayPause,
    Next,
    Previous,
    Stop,
}

impl MediaOp {
    pub const ALL: [MediaOp; 7] = [
        MediaOp::Mute,
        MediaOp::VolumeUp,
        MediaOp::VolumeDown,
        MediaOp::PlayPause,
        MediaOp::Next,
        MediaOp::Previous,
        MediaOp::Stop,
    ];
    pub fn label(self) -> &'static str {
        match self {
            MediaOp::Mute => "Mute (toggle)",
            MediaOp::VolumeUp => "Volume up",
            MediaOp::VolumeDown => "Volume down",
            MediaOp::PlayPause => "Play or pause",
            MediaOp::Next => "Next track",
            MediaOp::Previous => "Previous track",
            MediaOp::Stop => "Stop",
        }
    }
    /// The media key Windows sends for it.
    pub fn vk(self) -> u16 {
        match self {
            MediaOp::Mute => 0xAD,
            MediaOp::VolumeDown => 0xAE,
            MediaOp::VolumeUp => 0xAF,
            MediaOp::Next => 0xB0,
            MediaOp::Previous => 0xB1,
            MediaOp::Stop => 0xB2,
            MediaOp::PlayPause => 0xB3,
        }
    }
}

/// The kinds of action, in the order the "I want rKey to" dropdown lists them:
/// WinHotKey's five first, then rKey's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Launch,
    OpenFile,
    OpenFolder,
    TypeText,
    Window,
    OpenUrl,
    Run,
    Media,
    Desktop,
}

impl ActionKind {
    pub const ALL: [ActionKind; 9] = [
        ActionKind::Launch,
        ActionKind::OpenFile,
        ActionKind::OpenFolder,
        ActionKind::TypeText,
        ActionKind::Window,
        ActionKind::OpenUrl,
        ActionKind::Run,
        ActionKind::Media,
        ActionKind::Desktop,
    ];
    /// For the dropdown.
    pub fn label(self) -> &'static str {
        match self {
            ActionKind::Launch => "Launch an application",
            ActionKind::OpenFile => "Open a document",
            ActionKind::OpenFolder => "Open a folder",
            ActionKind::TypeText => "Type some text",
            ActionKind::Window => "Control the current window",
            ActionKind::OpenUrl => "Open a web page",
            ActionKind::Run => "Run a command",
            ActionKind::Media => "Change volume or media",
            ActionKind::Desktop => "Show or hide the desktop",
        }
    }
    /// For the Action column.
    pub fn short(self) -> &'static str {
        match self {
            ActionKind::Launch => "Launch application",
            ActionKind::OpenFile => "Open document",
            ActionKind::OpenFolder => "Open folder",
            ActionKind::TypeText => "Type text",
            ActionKind::Window => "Control window",
            ActionKind::OpenUrl => "Open web page",
            ActionKind::Run => "Run command",
            ActionKind::Media => "Volume and media",
            ActionKind::Desktop => "Show desktop",
        }
    }
    /// A fresh action of this kind, for the editor.
    pub fn blank(self) -> Action {
        match self {
            ActionKind::Launch => Action::Launch {
                path: String::new(),
                args: String::new(),
                start_in: String::new(),
                show: Show::Normal,
                if_running: IfRunning::Switch,
                admin: false,
                place: None,
                custom: None,
            },
            ActionKind::OpenFile => Action::OpenFile {
                path: String::new(),
            },
            ActionKind::OpenFolder => Action::OpenFolder {
                path: String::new(),
            },
            ActionKind::TypeText => Action::TypeText {
                text: String::new(),
                method: TypeMethod::Keys,
            },
            ActionKind::Window => Action::Window {
                op: WindowOp::Maximize,
                custom: None,
            },
            ActionKind::OpenUrl => Action::OpenUrl { url: String::new() },
            ActionKind::Run => Action::Run {
                command: String::new(),
                hidden: false,
            },
            ActionKind::Media => Action::Media { op: MediaOp::Mute },
            ActionKind::Desktop => Action::Desktop,
        }
    }
}

fn base_name(path: &str) -> &str {
    path.rsplit(['\\', '/'])
        .find(|s| !s.is_empty())
        .unwrap_or(path)
}

impl Action {
    pub fn kind(&self) -> ActionKind {
        match self {
            Action::Launch { .. } => ActionKind::Launch,
            Action::OpenFile { .. } => ActionKind::OpenFile,
            Action::OpenFolder { .. } => ActionKind::OpenFolder,
            Action::OpenUrl { .. } => ActionKind::OpenUrl,
            Action::TypeText { .. } => ActionKind::TypeText,
            Action::Window { .. } => ActionKind::Window,
            Action::Run { .. } => ActionKind::Run,
            Action::Media { .. } => ActionKind::Media,
            Action::Desktop => ActionKind::Desktop,
        }
    }

    /// What the Target column shows.
    pub fn target(&self) -> String {
        match self {
            Action::Launch { path, .. }
            | Action::OpenFile { path }
            | Action::OpenFolder { path } => path.clone(),
            Action::OpenUrl { url } => url.clone(),
            Action::TypeText { text, .. } => text.replace(['\r', '\n'], " "),
            Action::Run { command, .. } => command.clone(),
            Action::Window { .. } => "Current window".into(),
            Action::Media { .. } => "System volume".into(),
            Action::Desktop => "Toggle".into(),
        }
    }

    /// A name for a hotkey nobody named.
    pub fn default_name(&self) -> String {
        match self {
            Action::Launch { path, .. } => {
                let b = base_name(path);
                let b = b
                    .strip_suffix(".exe")
                    .or_else(|| b.strip_suffix(".EXE"))
                    .unwrap_or(b);
                if b.is_empty() {
                    "New app".into()
                } else {
                    b.into()
                }
            }
            Action::OpenFile { path } | Action::OpenFolder { path } => {
                let b = base_name(path);
                if b.is_empty() {
                    "Untitled".into()
                } else {
                    b.into()
                }
            }
            Action::OpenUrl { url } => {
                let host = url
                    .split("://")
                    .nth(1)
                    .unwrap_or(url)
                    .split('/')
                    .next()
                    .unwrap_or("");
                if host.is_empty() {
                    "Web page".into()
                } else {
                    host.into()
                }
            }
            Action::TypeText { text, .. } => {
                let short: String = text.chars().take(24).collect();
                format!("Type \u{201C}{short}\u{201D}")
            }
            Action::Window { op, .. } => op.label().into(),
            Action::Run { command, .. } => {
                if command.is_empty() {
                    "Command".into()
                } else {
                    command.clone()
                }
            }
            Action::Media { op } => op.label().into(),
            Action::Desktop => "Show or hide the desktop".into(),
        }
    }
}

impl Hotkey {
    pub fn display_name(&self) -> String {
        if self.name.trim().is_empty() {
            self.action.default_name()
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Parse(String),
    TooNew(u32),
    DuplicateId(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Parse(e) => write!(f, "config.toml has a mistake: {e}"),
            ConfigError::TooNew(v) => write!(
                f,
                "config.toml is version {v}, from a newer rKey. Update rKey to read it."
            ),
            ConfigError::DuplicateId(id) => write!(f, "config.toml uses the id \"{id}\" twice"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_toml(text: &str) -> Result<Config, ConfigError> {
        let cfg: Config = toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        if cfg.version > CONFIG_VERSION {
            return Err(ConfigError::TooNew(cfg.version));
        }
        let mut seen = std::collections::HashSet::new();
        for h in &cfg.hotkeys {
            if !seen.insert(h.id.as_str()) {
                return Err(ConfigError::DuplicateId(h.id.clone()));
            }
        }
        Ok(cfg)
    }

    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).expect("config always serializes");
        format!("# rKey hotkeys. Edit here or in the rKey window; rKey reloads on save.\n{body}")
    }

    pub fn get(&self, id: &str) -> Option<&Hotkey> {
        self.hotkeys.iter().find(|h| h.id == id)
    }

    /// A new id from a name: lower case, hyphens, unique in this config.
    pub fn new_id(&self, name: &str) -> String {
        let mut base: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        while base.contains("--") {
            base = base.replace("--", "-");
        }
        let base = base.trim_matches('-');
        let base = if base.is_empty() { "hotkey" } else { base };
        let base: String = base.chars().take(32).collect();
        if self.get(&base).is_none() {
            return base;
        }
        (2..)
            .map(|n| format!("{base}-{n}"))
            .find(|id| self.get(id).is_none())
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BENCH: &str = include_str!("../../../tools/bench-config.toml");

    #[test]
    fn bench_config_parses_and_round_trips() {
        let cfg = Config::from_toml(BENCH).unwrap();
        assert_eq!(cfg.hotkeys.len(), 16);
        let again = Config::from_toml(&cfg.to_toml()).unwrap();
        assert_eq!(cfg, again);
        let off = cfg.get("off").unwrap();
        assert!(!off.enabled);
        assert_eq!(
            cfg.get("only-in-notepad").unwrap().only_in,
            vec!["notepad.exe"]
        );
    }

    #[test]
    fn defaults_for_an_empty_file() {
        let cfg = Config::from_toml("").unwrap();
        assert_eq!(cfg, Config::default());
        assert_eq!(
            cfg.settings.settings_hotkey.unwrap().to_string(),
            "Win+Ctrl+F11"
        );
    }

    #[test]
    fn rejects_newer_versions_and_duplicate_ids() {
        assert!(matches!(
            Config::from_toml("version = 9"),
            Err(ConfigError::TooNew(9))
        ));
        let dup = r#"
[[hotkey]]
id = "a"
keys = "Win+A"
action = { type = "desktop" }
[[hotkey]]
id = "a"
keys = "Win+B"
action = { type = "desktop" }
"#;
        assert!(matches!(
            Config::from_toml(dup),
            Err(ConfigError::DuplicateId(_))
        ));
    }

    #[test]
    fn names_and_ids() {
        let cfg = Config::from_toml(BENCH).unwrap();
        assert_eq!(cfg.get("notepad").unwrap().display_name(), "notepad");
        assert_eq!(cfg.get("docs").unwrap().display_name(), "github.com");
        assert_eq!(cfg.new_id("Windows Terminal!"), "windows-terminal");
        assert_eq!(cfg.new_id("notepad"), "notepad-2");
        assert_eq!(cfg.new_id("???"), "hotkey");
    }

    #[test]
    fn launch_writes_only_what_differs_from_the_defaults() {
        let mut cfg = Config::default();
        cfg.hotkeys.push(Hotkey {
            id: "x".into(),
            keys: "Ctrl+E".parse().unwrap(),
            name: String::new(),
            enabled: true,
            only_in: vec![],
            action: Action::Launch {
                path: "C:\\x.exe".into(),
                args: String::new(),
                start_in: String::new(),
                show: Show::Normal,
                if_running: IfRunning::New,
                admin: false,
                place: None,
                custom: None,
            },
        });
        let text = cfg.to_toml();
        assert!(!text.contains("enabled"));
        assert!(!text.contains("if_running"));
        assert!(text.contains("keys = \"Ctrl+E\""));
    }
}
