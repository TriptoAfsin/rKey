// SPDX-License-Identifier: GPL-3.0-or-later
//! "Control the current window": maximize, halves, quarters, center, next
//! monitor, keep on top, close and custom positions. The maths is in
//! `rkey_core::geometry`; this file reads monitors and moves windows.

use rkey_core::config::{CustomRect, WindowOp};
use rkey_core::geometry::{self, Rect};
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    HWND_NOTOPMOST, HWND_TOPMOST, IsZoomed, PostMessageW, SC_CLOSE, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow,
    WM_SYSCOMMAND, WS_EX_TOPMOST,
};
use windows_sys::core::BOOL;

fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

/// The window an action should act on: the one in front, unless that's the
/// desktop or the taskbar.
pub fn target_window() -> Option<HWND> {
    // SAFETY: GetForegroundWindow takes no arguments.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    let mut buf = [0u16; 64];
    // SAFETY: buf's length is passed.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if matches!(
        class.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return None;
    }
    Some(hwnd)
}

pub fn window_rect(hwnd: HWND) -> Rect {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: r is a valid out pointer.
    unsafe { GetWindowRect(hwnd, &mut r) };
    to_rect(r)
}

/// The visible frame, without Windows 10/11's invisible resize borders.
fn frame_rect(hwnd: HWND) -> Rect {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: r is the RECT DWMWA_EXTENDED_FRAME_BOUNDS writes, sized correctly.
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if hr == 0 {
        to_rect(r)
    } else {
        window_rect(hwnd)
    }
}

/// The work area (screen minus taskbar) of the monitor the window is on.
pub fn work_area(hwnd: HWND) -> Rect {
    // SAFETY: MONITOR_DEFAULTTONEAREST always returns a monitor.
    let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    monitor_work(mon)
}

fn monitor_work(mon: HMONITOR) -> Rect {
    // SAFETY: zeroed MONITORINFO with cbSize set is what GetMonitorInfoW expects.
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        to_rect(mi.rcWork)
    }
}

unsafe extern "system" fn collect(mon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    // SAFETY: data is the &mut Vec passed to EnumDisplayMonitors below.
    let v = unsafe { &mut *(data as *mut Vec<Rect>) };
    v.push(monitor_work(mon));
    1
}

/// Every monitor's work area, left to right.
pub fn monitors() -> Vec<Rect> {
    let mut v: Vec<Rect> = Vec::new();
    // SAFETY: collect only uses data as &mut Vec<Rect> during the call.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(collect),
            &mut v as *mut _ as LPARAM,
        )
    };
    v.sort_by_key(|r| (r.left, r.top));
    v
}

pub fn dpi(hwnd: HWND) -> u32 {
    // SAFETY: plain query.
    let d = unsafe { GetDpiForWindow(hwnd) };
    if d == 0 { 96 } else { d }
}

/// Moves the window so its visible frame fills `target`.
fn place(hwnd: HWND, target: Rect) {
    let outer = window_rect(hwnd);
    let frame = frame_rect(hwnd);
    let (dl, dt) = (frame.left - outer.left, frame.top - outer.top);
    let (dr, db) = (outer.right - frame.right, outer.bottom - frame.bottom);
    let r = Rect::new(
        target.left - dl,
        target.top - dt,
        target.right + dr,
        target.bottom + db,
    );
    // SAFETY: plain call; a window of a higher integrity level just refuses.
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            r.left,
            r.top,
            r.width(),
            r.height(),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn restore_if_maximized(hwnd: HWND) -> bool {
    // SAFETY: plain calls.
    unsafe {
        if IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
            return true;
        }
    }
    false
}

pub fn apply(hwnd: HWND, op: WindowOp, custom: Option<&CustomRect>) {
    // SAFETY: each branch is a plain call on a window handle; failures (for
    // example an admin window when rKey isn't elevated) are harmless.
    unsafe {
        match op {
            WindowOp::Maximize => {
                ShowWindow(hwnd, SW_MAXIMIZE);
            }
            WindowOp::Minimize => {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
            WindowOp::Restore => {
                ShowWindow(hwnd, SW_RESTORE);
            }
            WindowOp::ToggleMaximize => {
                ShowWindow(
                    hwnd,
                    if IsZoomed(hwnd) != 0 {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            }
            WindowOp::Close => {
                PostMessageW(hwnd, WM_SYSCOMMAND, SC_CLOSE as usize, 0);
            }
            WindowOp::OnTop => {
                let topmost = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
                let after = if topmost {
                    HWND_NOTOPMOST
                } else {
                    HWND_TOPMOST
                };
                SetWindowPos(
                    hwnd,
                    after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            WindowOp::NextMonitor => {
                let mons = monitors();
                if mons.len() < 2 {
                    return;
                }
                let work = work_area(hwnd);
                let cur = mons.iter().position(|m| *m == work).unwrap_or(0);
                let to = mons[geometry::next_monitor(&mons, cur)];
                let was_max = restore_if_maximized(hwnd);
                let moved = geometry::move_to_monitor(frame_rect(hwnd), work, to);
                place(hwnd, moved);
                if was_max {
                    ShowWindow(hwnd, SW_MAXIMIZE);
                }
            }
            _ => {
                restore_if_maximized(hwnd);
                let work = work_area(hwnd);
                if let Some(t) =
                    geometry::target_rect(op, work, frame_rect(hwnd), custom, dpi(hwnd))
                {
                    place(hwnd, t);
                }
            }
        }
    }
}

/// Records the visible frame of a window as a custom position.
pub fn capture(hwnd: HWND) -> CustomRect {
    geometry::capture(frame_rect(hwnd), work_area(hwnd), dpi(hwnd))
}
