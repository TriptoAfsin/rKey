// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings window's few Win32 needs: talking to the daemon, reading its
//! memory and CPU for the status bar, staying single-instance, and running
//! `rkey.exe` commands (startup, import, capture) so that logic lives once.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SMTO_ABORTIFHUNG, SW_RESTORE, SendMessageTimeoutW, SetForegroundWindow,
    ShowWindow, WM_COPYDATA,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const WINDOW_TITLE: &str = "rKey";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Returns false (after bringing it forward) when a settings window is
/// already open.
pub fn claim_single_instance() -> bool {
    let name = wide(&rkey_core::instance::scoped("Local\\rKey.Settings"));
    // SAFETY: the mutex handle lives as long as the process.
    unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
    // SAFETY: reads this thread's last error, set just above.
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return true;
    }
    let title = wide(WINDOW_TITLE);
    // SAFETY: plain window lookups and activation.
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if !h.is_null() {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
    false
}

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

/// The folder Explorer should open for rKey's files. In the Store package,
/// Windows redirects %APPDATA% writes into the package's own LocalCache.
pub fn data_folder_for_explorer(dir: &std::path::Path) -> PathBuf {
    if !packaged() {
        return dir.to_path_buf();
    }
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
    let mut len = 0u32;
    // SAFETY: first asks for the length, then fills a buffer of that size.
    unsafe { GetCurrentPackageFamilyName(&mut len, std::ptr::null_mut()) };
    let mut buf = vec![0u16; len as usize];
    // SAFETY: as above.
    if unsafe { GetCurrentPackageFamilyName(&mut len, buf.as_mut_ptr()) } != 0 {
        return dir.to_path_buf();
    }
    let family = String::from_utf16_lossy(&buf[..buf.len().saturating_sub(1)]);
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let redirected = local
        .join("Packages")
        .join(family)
        .join(r"LocalCache\Roaming\rKey");
    if redirected.is_dir() {
        redirected
    } else {
        dir.to_path_buf()
    }
}

/// Windows' "Animation effects" (Settings > Accessibility > Visual effects).
/// rKey shows no motion when it's off.
pub fn system_animations() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut on: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into `on`.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            &mut on as *mut i32 as *mut _,
            0,
        )
    };
    on != 0
}

pub fn daemon_running() -> bool {
    let class = wide(&rkey_core::instance::scoped("rKey.Daemon"));
    // SAFETY: plain lookup.
    !unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }.is_null()
}

/// Same protocol as `rkey.exe`'s `send_to_daemon`.
pub fn send_to_daemon(command: &str) -> bool {
    let class = wide(&rkey_core::instance::scoped("rKey.Daemon"));
    // SAFETY: plain lookup.
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if hwnd.is_null() {
        return false;
    }
    let bytes = command.as_bytes();
    let cds = COPYDATASTRUCT {
        dwData: 0x524B,
        cbData: bytes.len() as u32,
        lpData: bytes.as_ptr() as *mut _,
    };
    let mut result = 0usize;
    // SAFETY: cds and bytes outlive the synchronous send.
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            0,
            &cds as *const _ as isize,
            SMTO_ABORTIFHUNG,
            3000,
            &mut result,
        ) != 0
    }
}

pub fn rkey_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("rkey.exe")))
        .unwrap_or_else(|| PathBuf::from("rkey.exe"))
}

pub fn start_daemon() -> bool {
    Command::new(rkey_exe()).spawn().is_ok()
}

/// Runs `rkey.exe <args>` hidden and returns what it printed.
pub fn rkey(args: &[&str]) -> Result<String, String> {
    let out = Command::new(rkey_exe())
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("couldn't run rkey.exe: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(text)
    } else {
        let err = String::from_utf8_lossy(&out.stderr)
            .trim()
            .trim_start_matches("rkey: ")
            .to_string();
        Err(if err.is_empty() { text } else { err })
    }
}

/// A process's private bytes and total CPU time, for the status bar.
pub struct Usage {
    pub private_kb: u64,
    pub cpu_100ns: u64,
}

pub fn usage(pid: u32) -> Option<Usage> {
    // SAFETY: the handle is checked and closed; out structs are sized for the calls.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        m.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
        let z = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut c, mut e, mut k, mut u) = (z, z, z, z);
        GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
        CloseHandle(h);
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        (ok != 0).then(|| Usage {
            private_kb: m.PrivateUsage as u64 / 1024,
            cpu_100ns: t(k) + t(u),
        })
    }
}

/// The font with Windows' caption button glyphs: Segoe Fluent Icons on
/// Windows 11, Segoe MDL2 Assets on Windows 10 (same code points).
pub fn caption_font() -> &'static str {
    static FONT: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let dir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        if std::path::Path::new(&dir)
            .join("Fonts")
            .join("SegoeIcons.ttf")
            .exists()
        {
            "Segoe Fluent Icons"
        } else {
            "Segoe MDL2 Assets"
        }
    })
}
