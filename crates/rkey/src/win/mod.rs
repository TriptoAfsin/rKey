// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything that calls Win32. `unsafe` lives only in this folder (AGENTS.md
//! rule 2), and each block says why it is sound.

pub mod actions;
pub mod daemon;
pub mod input;
pub mod process;
pub mod registry;
pub mod service;
pub mod startup;
pub mod tray;
pub mod window_ops;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// A null-terminated UTF-16 string for Win32.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// UTF-16 up to the first null.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// The window class of the daemon's hidden window, which the settings window
/// and the CLI find it by.
/// (`rKey.Daemon.<instance>` for a separate test instance: rkey_core::instance.)
pub fn daemon_class() -> String {
    rkey_core::instance::scoped("rKey.Daemon")
}
/// `COPYDATASTRUCT::dwData` for rKey's commands ("RK").
pub const COPYDATA_TAG: usize = 0x524B;

/// Whether this copy runs from the Microsoft Store's MSIX package. Startup is
/// then the manifest's startup task, managed in Windows Settings.
pub fn packaged() -> bool {
    use std::sync::OnceLock;
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| {
        let mut len = 0u32;
        // SAFETY: asks only for the length (no buffer). A packaged process
        // answers ERROR_INSUFFICIENT_BUFFER (122), any other one
        // APPMODEL_ERROR_NO_PACKAGE (15700).
        let r = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
        r != 15700
    })
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `%VAR%` in a path, expanded.
pub fn expand_env(s: &str) -> String {
    use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
    if !s.contains('%') {
        return s.to_string();
    }
    let src = wide(s);
    let mut buf = vec![0u16; 1024];
    // SAFETY: src is null-terminated; buf's length is passed, and the call
    // returns the size it needs when buf is too small.
    let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if n as usize > buf.len() {
        buf.resize(n as usize, 0);
        // SAFETY: as above, with a buffer of the size it asked for.
        unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    }
    if n == 0 {
        s.to_string()
    } else {
        from_wide(&buf)
    }
}

/// Sends a command ("reload", "pause", "resume", "quit", "settings") to the
/// running daemon. Returns false when no daemon is running.
pub fn send_to_daemon(command: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
    };
    let class = wide(daemon_class());
    // SAFETY: class is a valid null-terminated string; a null title matches any.
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if hwnd.is_null() {
        return false;
    }
    let bytes = command.as_bytes();
    let cds = COPYDATASTRUCT {
        dwData: COPYDATA_TAG,
        cbData: bytes.len() as u32,
        lpData: bytes.as_ptr() as *mut _,
    };
    let mut result = 0usize;
    // SAFETY: cds and bytes outlive the synchronous send; WM_COPYDATA copies the
    // data into the receiver before returning.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            0,
            &cds as *const _ as isize,
            SMTO_ABORTIFHUNG,
            3000,
            &mut result,
        )
    };
    ok != 0
}
