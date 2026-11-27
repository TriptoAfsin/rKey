// SPDX-License-Identifier: GPL-3.0-or-later
//! Processes and their windows: which exe owns a window, and finding a
//! running app's main window to switch to it.

use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows_sys::core::BOOL;

use super::from_wide;

/// The full path of a process's exe.
pub fn exe_path(pid: u32) -> Option<String> {
    // SAFETY: OpenProcess returns null on failure; the handle is closed below.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: buf and len describe a valid buffer.
    let ok =
        unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) };
    // SAFETY: h came from OpenProcess.
    unsafe { CloseHandle(h) };
    (ok != 0).then(|| from_wide(&buf[..len as usize]))
}

pub fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: pid is a valid out pointer; an invalid hwnd just yields 0.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

/// The exe file name (`chrome.exe`) of the window's process, lower case.
pub fn window_exe_name(hwnd: HWND) -> Option<String> {
    let path = exe_path(window_pid(hwnd))?;
    Some(
        path.rsplit('\\')
            .next()
            .unwrap_or(&path)
            .to_ascii_lowercase(),
    )
}

/// Process ids whose exe matches `path` (a full path, or just a file name).
pub fn pids_for_exe(path: &str) -> Vec<u32> {
    let want = path.trim().trim_matches('"').to_ascii_lowercase();
    let want_name = want.rsplit('\\').next().unwrap_or(&want).to_string();
    let full = want.contains('\\');
    let mut out = Vec::new();
    // SAFETY: the snapshot handle is checked and closed; entry.dwSize is set
    // before the first call as the API requires.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let name = from_wide(&entry.szExeFile).to_ascii_lowercase();
            if name == want_name {
                let matches = !full
                    || exe_path(entry.th32ProcessID)
                        .is_some_and(|p| p.to_ascii_lowercase() == want);
                if matches {
                    out.push(entry.th32ProcessID);
                }
            }
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
    }
    out
}

struct Find {
    pids: Vec<u32>,
    found: HWND,
}

unsafe extern "system" fn find_main(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the &mut Find passed to EnumWindows below, alive for the call.
    let f = unsafe { &mut *(lparam as *mut Find) };
    // SAFETY: plain queries on a window handle EnumWindows gave us.
    let main = unsafe { IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() };
    if main && f.pids.contains(&window_pid(hwnd)) {
        f.found = hwnd;
        return 0;
    }
    1
}

/// The first visible, unowned top-level window of any of these processes.
pub fn main_window(pids: &[u32]) -> Option<HWND> {
    if pids.is_empty() {
        return None;
    }
    let mut f = Find {
        pids: pids.to_vec(),
        found: std::ptr::null_mut(),
    };
    // SAFETY: find_main only uses lparam as &mut Find for the duration of the call.
    unsafe { EnumWindows(Some(find_main), &mut f as *mut Find as LPARAM) };
    (!f.found.is_null()).then_some(f.found)
}

/// Brings a window to the front, restoring it if minimized.
pub fn focus(hwnd: HWND) {
    // SAFETY: plain calls on a window handle; failures are harmless.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}
