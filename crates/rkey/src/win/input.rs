// SPDX-License-Identifier: GPL-3.0-or-later
//! Pressing keys and the clipboard: typing text, pasting, media keys.

use std::mem::size_of;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput, VK_CONTROL, VK_LWIN,
    VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT,
};

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    if inputs.is_empty() {
        return;
    }
    // SAFETY: inputs is a valid slice of INPUT and its length is passed.
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
}

/// Waits (up to a second and a half) until the user lets go of the hotkey's
/// modifiers, so typed text doesn't come out as Ctrl+letter shortcuts.
pub fn wait_for_modifiers_up() {
    let deadline = Instant::now() + Duration::from_millis(1500);
    let held = || {
        [VK_LWIN, VK_RWIN, VK_CONTROL, VK_MENU, VK_SHIFT]
            .iter()
            // SAFETY: GetAsyncKeyState only reads key state.
            .any(|&vk| unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0)
    };
    while held() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// Presses and releases one key, e.g. a media key.
pub fn tap(vk: u16, extended: bool) {
    let ext = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    send(&[key(vk, 0, ext), key(vk, 0, ext | KEYEVENTF_KEYUP)]);
}

/// Presses a combination: modifiers down, the key, modifiers up.
pub fn combo(mods: &[u16], vk: u16) {
    let mut v: Vec<INPUT> = mods.iter().map(|&m| key(m, 0, 0)).collect();
    v.push(key(vk, 0, 0));
    v.push(key(vk, 0, KEYEVENTF_KEYUP));
    v.extend(mods.iter().rev().map(|&m| key(m, 0, KEYEVENTF_KEYUP)));
    send(&v);
}

/// Types text as Unicode key presses. New lines are Enter.
pub fn type_text(text: &str) {
    let mut batch = Vec::new();
    let text = text.replace("\r\n", "\n");
    for unit in text.encode_utf16() {
        if unit == b'\n' as u16 {
            batch.push(key(VK_RETURN, 0, 0));
            batch.push(key(VK_RETURN, 0, KEYEVENTF_KEYUP));
        } else {
            batch.push(key(0, unit, KEYEVENTF_UNICODE));
            batch.push(key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        // Small batches, so slow apps keep up.
        if batch.len() >= 64 {
            send(&batch);
            batch.clear();
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    send(&batch);
}

fn open_clipboard() -> bool {
    for _ in 0..10 {
        // SAFETY: a null owner is allowed; the clipboard is closed in every path below.
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The clipboard's text, if it holds any.
pub fn clipboard_text() -> Option<String> {
    if !open_clipboard() {
        return None;
    }
    // SAFETY: the clipboard is open; the handle is only read while locked and
    // the clipboard is closed before returning.
    let out = unsafe {
        let h = GetClipboardData(CF_UNICODETEXT as u32);
        if h.is_null() {
            None
        } else {
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                None
            } else {
                let len = GlobalSize(h) / 2;
                let s = std::slice::from_raw_parts(p, len);
                let text = super::from_wide(s);
                GlobalUnlock(h);
                Some(text)
            }
        }
    };
    // SAFETY: opened above.
    unsafe { CloseClipboard() };
    out
}

/// Puts text on the clipboard.
pub fn set_clipboard_text(text: &str) -> bool {
    let w = super::wide(text);
    if !open_clipboard() {
        return false;
    }
    // SAFETY: the clipboard is open. The global block is sized for `w`, filled
    // while locked, and owned by the clipboard once SetClipboardData succeeds.
    let ok = unsafe {
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if h.is_null() {
            false
        } else {
            let p = GlobalLock(h) as *mut u16;
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            GlobalUnlock(h);
            !SetClipboardData(CF_UNICODETEXT as u32, h as HANDLE).is_null()
        }
    };
    // SAFETY: opened above.
    unsafe { CloseClipboard() };
    ok
}

/// Pastes text through the clipboard, then puts back what was there.
pub fn paste_text(text: &str) {
    let before = clipboard_text();
    if !set_clipboard_text(text) {
        type_text(text);
        return;
    }
    combo(&[VK_CONTROL], b'V' as u16);
    // Give the app time to read the clipboard before restoring it.
    std::thread::sleep(Duration::from_millis(400));
    if let Some(old) = before {
        set_clipboard_text(&old);
    }
}
