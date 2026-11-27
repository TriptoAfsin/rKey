// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray icon and its menu (DESIGN.md, "Tray menu").

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetSystemMetrics, HICON, IMAGE_ICON,
    LR_DEFAULTCOLOR, LoadImageW, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, SM_CXSMICON,
    SetForegroundWindow, SetMenuDefaultItem, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu,
};

use super::{registry, wide};

/// The callback message the tray icon sends to the daemon window.
pub const WM_TRAY: u32 = 0x8000 + 1; // WM_APP + 1

pub const CMD_OPEN: usize = 1;
pub const CMD_PAUSE: usize = 2;
pub const CMD_RELOAD: usize = 3;
pub const CMD_STARTUP: usize = 4;
pub const CMD_EXIT: usize = 5;

/// Icon resources in `rkey.rc`.
const ICON_TRAY_LIGHT_GLYPH: u16 = 2; // for a dark taskbar
const ICON_TRAY_DARK_GLYPH: u16 = 3; // for a light taskbar

fn taskbar_is_light() -> bool {
    registry::get_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "SystemUsesLightTheme",
    ) == Some(1)
}

fn load_icon() -> HICON {
    let id = if taskbar_is_light() {
        ICON_TRAY_DARK_GLYPH
    } else {
        ICON_TRAY_LIGHT_GLYPH
    };
    // SAFETY: loads an icon resource from this exe by its numeric id
    // (MAKEINTRESOURCE); a missing one returns null, which Windows accepts.
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON);
        LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            id as usize as *const u16,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
    }
}

fn data(hwnd: HWND, paused: bool) -> NOTIFYICONDATAW {
    // SAFETY: NOTIFYICONDATAW is plain data; zero is a valid starting point.
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = load_icon();
    let tip = if paused {
        "rKey: hotkeys paused"
    } else {
        "rKey"
    };
    for (i, c) in tip.encode_utf16().take(d.szTip.len() - 1).enumerate() {
        d.szTip[i] = c;
    }
    d
}

pub fn add(hwnd: HWND, paused: bool) {
    let d = data(hwnd, paused);
    // SAFETY: d is a fully initialised NOTIFYICONDATAW.
    unsafe { Shell_NotifyIconW(NIM_ADD, &d) };
}

pub fn update(hwnd: HWND, paused: bool) {
    let d = data(hwnd, paused);
    // SAFETY: as in add.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
}

/// Shows a notification from the tray icon.
pub fn notify(hwnd: HWND, paused: bool, title: &str, text: &str) {
    use windows_sys::Win32::UI::Shell::{NIF_INFO, NIIF_INFO, NIIF_RESPECT_QUIET_TIME};
    let mut d = data(hwnd, paused);
    d.uFlags |= NIF_INFO;
    d.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
    for (i, c) in title
        .encode_utf16()
        .take(d.szInfoTitle.len() - 1)
        .enumerate()
    {
        d.szInfoTitle[i] = c;
    }
    for (i, c) in text.encode_utf16().take(d.szInfo.len() - 1).enumerate() {
        d.szInfo[i] = c;
    }
    // SAFETY: d is a fully initialised NOTIFYICONDATAW.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
}

pub fn remove(hwnd: HWND) {
    let d = data(hwnd, false);
    // SAFETY: as in add.
    unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
}

/// Shows the menu at the cursor and returns the chosen command, or 0.
/// `supervised`: the rKey service started this copy, so "Exit" would only
/// bring it straight back; the menu offers a restart and says why instead.
pub fn menu(hwnd: HWND, paused: bool, starts_at_sign_in: bool, supervised: bool) -> usize {
    let item = |m, flags: u32, id: usize, text: &str| {
        let t = wide(text);
        // SAFETY: m is a live menu; the text is copied by AppendMenuW.
        unsafe { AppendMenuW(m, MF_STRING | flags, id, t.as_ptr()) };
    };
    // SAFETY: the menu is created, shown modally and destroyed here.
    unsafe {
        let m = CreatePopupMenu();
        item(m, 0, CMD_OPEN, "Open rKey");
        item(
            m,
            if paused { MF_CHECKED } else { 0 },
            CMD_PAUSE,
            "Pause all hotkeys",
        );
        item(m, 0, CMD_RELOAD, "Reload");
        if supervised {
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            item(m, MF_GRAYED, 0, "Started by the rKey service");
            item(m, 0, CMD_EXIT, "Restart rKey");
        } else {
            item(
                m,
                if starts_at_sign_in { MF_CHECKED } else { 0 },
                CMD_STARTUP,
                "Start at sign-in",
            );
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            item(m, 0, CMD_EXIT, "Exit");
        }
        SetMenuDefaultItem(m, CMD_OPEN as u32, 0);
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        // The menu only closes on an outside click if our window is in front.
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(m);
        cmd.max(0) as usize
    }
}
