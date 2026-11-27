// SPDX-License-Identifier: GPL-3.0-or-later
//! Running a hotkey's action. Each runs on its own short-lived thread, so a
//! slow launch never blocks the next hotkey.

use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};

use rkey_core::config::{Action, IfRunning, Show, TypeMethod, WindowOp};
use rkey_core::template;
use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::GetProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_LWIN;
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SW_SHOWMAXIMIZED, SW_SHOWMINNOACTIVE, SW_SHOWNORMAL,
};

use super::{expand_env, input, process, wide, window_ops};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// Runs an action on a new thread.
pub fn spawn(action: Action) {
    let _ = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            // SAFETY: COM is initialised once on this new thread, as ShellExecuteEx asks.
            unsafe {
                CoInitializeEx(
                    std::ptr::null(),
                    (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
                )
            };
            if let Err(e) = run(&action) {
                super::daemon::log(&format!("action failed: {e}"));
            }
        });
}

/// Runs an action now, on this thread. Errors are short, plain sentences.
pub fn run(action: &Action) -> Result<(), String> {
    match action {
        Action::Launch {
            path,
            args,
            start_in,
            show,
            if_running,
            admin,
            place,
            custom,
        } => {
            let path = expand_env(path);
            if *if_running == IfRunning::Switch
                && let Some(w) = process::main_window(&process::pids_for_exe(&path))
            {
                process::focus(w);
                return Ok(());
            }
            let n_show = match show {
                Show::Normal => SW_SHOWNORMAL,
                Show::Minimized => SW_SHOWMINNOACTIVE,
                Show::Maximized => SW_SHOWMAXIMIZED,
            };
            // SAFETY: plain query.
            let before = unsafe { GetForegroundWindow() };
            let pid = shell_execute(
                if *admin { "runas" } else { "open" },
                &path,
                &expand_env(args),
                &expand_env(start_in),
                n_show,
            )?;
            if let Some(op) = place {
                place_new_window(pid, before, *op, custom.as_ref());
            }
            Ok(())
        }
        Action::OpenFile { path } | Action::OpenFolder { path } => {
            shell_execute("open", &expand_env(path), "", "", SW_SHOWNORMAL).map(|_| ())
        }
        Action::OpenUrl { url } => shell_execute("open", url, "", "", SW_SHOWNORMAL).map(|_| ()),
        Action::TypeText { text, method } => {
            let text = template::expand(text, placeholder);
            input::wait_for_modifiers_up();
            match method {
                TypeMethod::Keys => input::type_text(&text),
                TypeMethod::Paste => input::paste_text(&text),
            }
            Ok(())
        }
        Action::Window { op, custom } => {
            if let Some(w) = window_ops::target_window() {
                window_ops::apply(w, *op, custom.as_ref());
            }
            Ok(())
        }
        Action::Run { command, hidden } => {
            let flags = if *hidden {
                CREATE_NO_WINDOW
            } else {
                CREATE_NEW_CONSOLE
            };
            std::process::Command::new("cmd.exe")
                .raw_arg(format!("/c {}", expand_env(command)))
                .creation_flags(flags)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("couldn't run \"{command}\": {e}"))
        }
        Action::Media { op } => {
            input::tap(op.vk(), true);
            Ok(())
        }
        Action::Desktop => {
            input::wait_for_modifiers_up();
            input::combo(&[VK_LWIN], b'D' as u16);
            Ok(())
        }
    }
}

fn placeholder(name: &str) -> Option<String> {
    // SAFETY: GetLocalTime fills a SYSTEMTIME.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    match name {
        "date" => Some(format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)),
        "time" => Some(format!("{:02}:{:02}", t.wHour, t.wMinute)),
        "clipboard" => input::clipboard_text(),
        _ => None,
    }
}

/// Opens something the way Explorer would. Returns the new process id, if any.
fn shell_execute(
    verb: &str,
    file: &str,
    args: &str,
    dir: &str,
    n_show: i32,
) -> Result<u32, String> {
    if file.trim().is_empty() {
        return Err("nothing to open: the target is empty".into());
    }
    let (verb_w, file_w, args_w, dir_w) = (wide(verb), wide(file), wide(args), wide(dir));
    // SAFETY: every string outlives the synchronous call (SEE_MASK_NOASYNC);
    // the process handle, when returned, is closed below.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = verb_w.as_ptr();
        info.lpFile = file_w.as_ptr();
        info.lpParameters = if args.is_empty() {
            std::ptr::null()
        } else {
            args_w.as_ptr()
        };
        info.lpDirectory = if dir.is_empty() {
            std::ptr::null()
        } else {
            dir_w.as_ptr()
        };
        info.nShow = n_show;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(format!("Windows couldn't open \"{file}\""));
        }
        let pid = if info.hProcess.is_null() {
            0
        } else {
            GetProcessId(info.hProcess)
        };
        if !info.hProcess.is_null() {
            CloseHandle(info.hProcess);
        }
        Ok(pid)
    }
}

/// Waits (up to 10 s) for a launched app's window, then puts it in place.
/// Apps that hand off to another process (Windows Terminal, Store apps) are
/// caught as the new window that comes to the front.
fn place_new_window(
    pid: u32,
    before: HWND,
    op: WindowOp,
    custom: Option<&rkey_core::config::CustomRect>,
) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(120));
        let own = if pid != 0 {
            process::main_window(&[pid])
        } else {
            None
        };
        // SAFETY: plain query.
        let front = unsafe { GetForegroundWindow() };
        let w = own.or_else(|| (!front.is_null() && front != before).then_some(front));
        if let Some(w) = w {
            // Let it finish sizing itself first.
            std::thread::sleep(Duration::from_millis(150));
            window_ops::apply(w, op, custom);
            return;
        }
    }
}
