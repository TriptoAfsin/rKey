// SPDX-License-Identifier: GPL-3.0-or-later
//! `status.json`: what the daemon managed to register, written after every
//! load so the settings window can show "taken by another program".

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct DaemonStatus {
    pub pid: u32,
    pub paused: bool,
    /// The config failed to load; the daemon kept the last good one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_error: Option<String>,
    pub hotkeys: Vec<HotkeyStatus>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct HotkeyStatus {
    pub id: String,
    pub keys: String,
    pub state: RegState,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RegState {
    Registered,
    /// `RegisterHotKey` failed: another program holds it.
    Taken,
    /// Only for some apps, waiting for one of them to be in front.
    Waiting,
    Disabled,
}

impl DaemonStatus {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("status serializes")
    }
    pub fn from_json(s: &str) -> Option<DaemonStatus> {
        serde_json::from_str(s).ok()
    }
    pub fn state_of(&self, id: &str) -> Option<RegState> {
        self.hotkeys.iter().find(|h| h.id == id).map(|h| h.state)
    }
}
