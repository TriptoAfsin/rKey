// SPDX-License-Identifier: GPL-3.0-or-later
//! Separate rKey instances, for end-to-end tests.
//!
//! `RKEY_INSTANCE=<name>` (letters, digits and hyphens) gives a copy of rKey its
//! own daemon window class, single-instance locks and WinHotKey registry key,
//! so tests (crates/rkey-e2e) run beside a real rKey without either one seeing
//! the other. Unset, everything has its normal name.

/// The instance name, if `RKEY_INSTANCE` is set to a valid one.
pub fn name() -> Option<String> {
    let v = std::env::var("RKEY_INSTANCE").ok()?;
    let ok =
        !v.is_empty() && v.len() <= 32 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(v)
}

/// `base`, or `base.<instance>` for a separate instance.
pub fn scoped(base: &str) -> String {
    match name() {
        Some(n) => format!("{base}.{n}"),
        None => base.to_string(),
    }
}

/// Where WinHotKey's hotkeys are read from: its real key, or a test key under
/// `Software\rKey-e2e\<instance>` for a separate instance.
pub fn winhotkey_registry_key() -> String {
    match name() {
        Some(n) => winhotkey_test_key(&n),
        None => crate::winhotkey::REGISTRY_KEY.to_string(),
    }
}

/// The test WinHotKey key for instance `name` (what the e2e tests fill in).
pub fn winhotkey_test_key(name: &str) -> String {
    format!(r"Software\rKey-e2e\{name}\WinHotKey\Default")
}
