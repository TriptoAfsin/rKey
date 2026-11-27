// SPDX-License-Identifier: GPL-3.0-or-later
//! The daemon: one hidden window, its message loop, the hotkeys and the tray.
//!
//! It sleeps in `MsgWaitForMultipleObjects` until a hotkey, a tray click, a
//! command from the settings window or a change to `config.toml` wakes it.
//! Nothing polls, so idle CPU is 0 %.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

use rkey_core::config::Config;
use rkey_core::paths::{self, CONFIG_FILE, STATUS_FILE};
use rkey_core::status::{DaemonStatus, HotkeyStatus, RegState};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT,
    WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindFirstChangeNotificationW,
    FindNextChangeNotification,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, INFINITE, SetProcessWorkingSetSize,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EVENT_SYSTEM_FOREGROUND,
    GetForegroundWindow, KillTimer, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    PostQuitMessage, QS_ALLINPUT, RegisterClassW, RegisterWindowMessageW, SetTimer,
    TranslateMessage, WINEVENT_OUTOFCONTEXT, WM_COPYDATA, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK,
    WM_QUIT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_POPUP,
};

use super::{COPYDATA_TAG, actions, daemon_class, process, startup, tray, wide};

const SETTINGS_HOTKEY_ID: i32 = 0xBF00;
const TIMER_RELOAD: usize = 1;

struct Daemon {
    hwnd: HWND,
    dir: PathBuf,
    cfg: Config,
    /// When the loaded config.toml was written, to skip no-op reloads.
    loaded_stamp: Option<(SystemTime, u64)>,
    config_error: Option<String>,
    paused: bool,
    /// Started by the rKey service (`rkey.exe --supervised`).
    supervised: bool,
    /// Registered ids (index + 1) of hotkeys that work everywhere.
    global: Vec<i32>,
    /// Registered ids of app-specific hotkeys, right now.
    scoped: Vec<i32>,
    hook: HWINEVENTHOOK,
    taskbar_created: u32,
}

thread_local! {
    static DAEMON: RefCell<Option<Daemon>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Daemon) -> R) -> Option<R> {
    DAEMON.with(|d| d.try_borrow_mut().ok().and_then(|mut d| d.as_mut().map(f)))
}

/// Appends a line to `rkey.log`, kept under 256 KB.
pub fn log(line: &str) {
    let path = paths::current_data_dir().join("rkey.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// Gives back the pages used while starting or reloading (AGENTS.md, "Memory
/// rules"). They return only if a hotkey needs them.
fn trim_memory() {
    // SAFETY: (usize::MAX, usize::MAX) is the documented "trim now" request.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

fn stamp(path: &std::path::Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

impl Daemon {
    fn config_path(&self) -> PathBuf {
        self.dir.join(CONFIG_FILE)
    }

    /// Reads config.toml. A broken file keeps the last good config.
    fn load(&mut self, force: bool) {
        let path = self.config_path();
        let s = stamp(&path);
        if !force && s.is_some() && s == self.loaded_stamp {
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => match Config::from_toml(&text) {
                Ok(cfg) => {
                    self.cfg = cfg;
                    self.config_error = None;
                }
                Err(e) => {
                    log(&format!("config not loaded: {e}"));
                    self.config_error = Some(e.to_string());
                }
            },
            Err(_) => {
                // First run: write the defaults so there's a file to edit.
                self.cfg = Config::default();
                self.config_error = None;
                let _ = paths::save_atomic(&path, &self.cfg.to_toml());
            }
        }
        self.loaded_stamp = stamp(&path);
        self.register_all();
    }

    fn unregister_all(&mut self) {
        for id in self.global.drain(..).chain(self.scoped.drain(..)) {
            // SAFETY: id was registered on this window.
            unsafe { UnregisterHotKey(self.hwnd, id) };
        }
        // SAFETY: unregistering an id that isn't registered is harmless.
        unsafe { UnregisterHotKey(self.hwnd, SETTINGS_HOTKEY_ID) };
    }

    fn register_all(&mut self) {
        self.unregister_all();
        if let Some(chord) = self.cfg.settings.settings_hotkey {
            // SAFETY: plain call on our own window.
            unsafe {
                RegisterHotKey(
                    self.hwnd,
                    SETTINGS_HOTKEY_ID,
                    chord.mods.win32() | MOD_NOREPEAT,
                    chord.vk as u32,
                )
            };
        }
        let mut status = Vec::new();
        let mut any_scoped = false;
        for (i, h) in self.cfg.hotkeys.iter().enumerate() {
            let id = i as i32 + 1;
            let state = if !h.enabled || self.paused {
                RegState::Disabled
            } else if !h.only_in.is_empty() {
                any_scoped = true;
                RegState::Waiting
            } else {
                // SAFETY: plain call on our own window.
                let ok = unsafe {
                    RegisterHotKey(
                        self.hwnd,
                        id,
                        h.keys.mods.win32() | MOD_NOREPEAT,
                        h.keys.vk as u32,
                    )
                };
                if ok != 0 {
                    self.global.push(id);
                    RegState::Registered
                } else {
                    RegState::Taken
                }
            };
            status.push(HotkeyStatus {
                id: h.id.clone(),
                keys: h.keys.to_string(),
                state,
            });
        }
        // Watch which app is in front only while some hotkey needs it.
        if any_scoped && self.hook.is_null() {
            // SAFETY: an out-of-context hook delivered to this thread's message loop.
            self.hook = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    std::ptr::null_mut(),
                    Some(on_foreground),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
        } else if !any_scoped && !self.hook.is_null() {
            // SAFETY: the hook was set above.
            unsafe { UnhookWinEvent(self.hook) };
            self.hook = std::ptr::null_mut();
        }
        if any_scoped {
            // SAFETY: plain query.
            let front = unsafe { GetForegroundWindow() };
            self.apply_scope(front);
        }
        self.write_status(status);
        trim_memory();
    }

    /// Registers the app-specific hotkeys for the app in front, and drops the rest.
    fn apply_scope(&mut self, front: HWND) {
        for id in self.scoped.drain(..) {
            // SAFETY: id was registered on this window.
            unsafe { UnregisterHotKey(self.hwnd, id) };
        }
        if self.paused {
            return;
        }
        let Some(exe) = process::window_exe_name(front) else {
            return;
        };
        for (i, h) in self.cfg.hotkeys.iter().enumerate() {
            if h.enabled && h.only_in.iter().any(|a| a.eq_ignore_ascii_case(&exe)) {
                let id = i as i32 + 1;
                // SAFETY: plain call on our own window.
                if unsafe {
                    RegisterHotKey(
                        self.hwnd,
                        id,
                        h.keys.mods.win32() | MOD_NOREPEAT,
                        h.keys.vk as u32,
                    )
                } != 0
                {
                    self.scoped.push(id);
                }
            }
        }
    }

    fn write_status(&self, hotkeys: Vec<HotkeyStatus>) {
        let s = DaemonStatus {
            pid: std::process::id(),
            paused: self.paused,
            config_error: self.config_error.clone(),
            hotkeys,
        };
        let _ = std::fs::write(self.dir.join(STATUS_FILE), s.to_json());
    }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.register_all();
        tray::update(self.hwnd, paused);
    }
}

/// Starts the settings window, which brings itself to the front if it's
/// already open.
pub fn open_settings() {
    let exe = super::exe_dir().join("rkey-settings.exe");
    let _ = std::process::Command::new(exe).spawn();
}

unsafe extern "system" fn on_foreground(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    with(|d| d.apply_scope(hwnd));
}

fn on_command(cmd: &str) -> bool {
    match cmd {
        "reload" => with(|d| d.load(true)).is_some(),
        "pause" => with(|d| d.set_paused(true)).is_some(),
        "resume" => with(|d| d.set_paused(false)).is_some(),
        "settings" => {
            open_settings();
            true
        }
        // The settings window closed: say rKey is still here, in the tray.
        "window-closed" => with(|d| {
            if d.cfg.settings.close_notice {
                let keys = d
                    .cfg
                    .settings
                    .settings_hotkey
                    .map(|c| c.to_string().replace('+', " + "));
                let how = match keys {
                    Some(k) => format!(
                        "Your hotkeys keep working. Open rKey from the tray icon, or press {k}."
                    ),
                    None => "Your hotkeys keep working. Open rKey from the tray icon.".to_string(),
                };
                tray::notify(d.hwnd, d.paused, "rKey is still running", &how);
            }
        })
        .is_some(),
        "quit" => {
            with(|d| d.hwnd).map(|h| {
                // SAFETY: our own window.
                unsafe { DestroyWindow(h) }
            });
            true
        }
        _ => {
            if let Some(id) = cmd.strip_prefix("run:")
                && let Some(action) = with(|d| d.cfg.get(id).map(|h| h.action.clone())).flatten()
            {
                actions::spawn(action);
                return true;
            }
            false
        }
    }
}

fn on_tray_menu(hwnd: HWND) {
    let paused = with(|d| d.paused).unwrap_or(false);
    let starts = startup::status() != startup::Startup::Off;
    let supervised = with(|d| d.supervised).unwrap_or(false);
    // No borrow is held here: the menu runs its own message loop.
    match tray::menu(hwnd, paused, starts, supervised) {
        tray::CMD_OPEN => open_settings(),
        tray::CMD_PAUSE => {
            with(|d| d.set_paused(!paused));
        }
        tray::CMD_RELOAD => {
            with(|d| d.load(true));
        }
        tray::CMD_STARTUP => {
            // May ask for admin rights, so it runs off the message loop.
            std::thread::spawn(move || {
                let r = if starts {
                    startup::set(startup::Startup::Off)
                } else {
                    startup::set(startup::Startup::On)
                };
                if let Err(e) = r {
                    log(&format!("start at sign-in: {e}"));
                }
            });
        }
        tray::CMD_EXIT => {
            // SAFETY: our own window.
            unsafe { DestroyWindow(hwnd) };
        }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let id = wparam as i32;
            if id == SETTINGS_HOTKEY_ID {
                open_settings();
            } else if let Some(action) = with(|d| {
                d.cfg
                    .hotkeys
                    .get((id - 1) as usize)
                    .map(|h| h.action.clone())
            })
            .flatten()
            {
                actions::spawn(action);
            }
            0
        }
        tray::WM_TRAY => {
            match lparam as u32 {
                WM_LBUTTONDBLCLK => open_settings(),
                WM_RBUTTONUP => on_tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COPYDATA => {
            // SAFETY: for WM_COPYDATA, lparam points at a COPYDATASTRUCT valid
            // for the duration of this call.
            let cds = unsafe { &*(lparam as *const COPYDATASTRUCT) };
            if cds.dwData != COPYDATA_TAG || cds.lpData.is_null() {
                return 0;
            }
            // SAFETY: lpData holds cbData bytes, valid during this call.
            let bytes =
                unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) };
            let cmd = String::from_utf8_lossy(bytes).into_owned();
            on_command(cmd.trim()) as LRESULT
        }
        WM_TIMER if wparam == TIMER_RELOAD => {
            // SAFETY: our own timer.
            unsafe { KillTimer(hwnd, TIMER_RELOAD) };
            with(|d| d.load(false));
            0
        }
        WM_DESTROY => {
            with(|d| {
                d.unregister_all();
                tray::remove(d.hwnd);
            });
            // SAFETY: ends the message loop.
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            if with(|d| d.taskbar_created == msg).unwrap_or(false) {
                // Explorer restarted: the tray icon must be added again.
                tray::add(hwnd, with(|d| d.paused).unwrap_or(false));
                return 0;
            }
            // SAFETY: default handling.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

pub fn run(supervised: bool) {
    // SAFETY: called once before any window exists.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    // One daemon per user session. A second start just asks the first to reload.
    let mutex_name = wide(rkey_core::instance::scoped("Local\\rKey.Daemon"));
    // SAFETY: the mutex is kept for the life of the process.
    let _mutex: HANDLE = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
    // SAFETY: reads this thread's last error, set by CreateMutexW.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        super::send_to_daemon("reload");
        return;
    }

    let class = wide(daemon_class());
    // SAFETY: registers a window class whose name outlives it, then creates a
    // hidden popup window of that class (a real window, so the tray menu can
    // take focus; it's never shown).
    let hwnd = unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        log("couldn't create the daemon window");
        return;
    }
    let tb = wide("TaskbarCreated");
    let dir = paths::current_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    DAEMON.with(|d| {
        *d.borrow_mut() = Some(Daemon {
            hwnd,
            dir: dir.clone(),
            cfg: Config::default(),
            loaded_stamp: None,
            config_error: None,
            paused: false,
            supervised,
            global: Vec::new(),
            scoped: Vec::new(),
            hook: std::ptr::null_mut(),
            // SAFETY: registers (or looks up) a message name.
            taskbar_created: unsafe { RegisterWindowMessageW(tb.as_ptr()) },
        })
    });
    with(|d| d.load(true));
    tray::add(hwnd, false);
    trim_memory();

    // Watch the folder for edits to config.toml (by the settings window or by hand).
    let dir_w = wide(&dir);
    // SAFETY: a change handle on our data folder, used only in this loop.
    let change = unsafe {
        FindFirstChangeNotificationW(
            dir_w.as_ptr(),
            0,
            FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME,
        )
    };
    let watching = change != INVALID_HANDLE_VALUE && !change.is_null();

    // SAFETY: a standard message loop that also waits on the change handle.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let handles = [change];
            let n = if watching { 1 } else { 0 };
            let r = MsgWaitForMultipleObjects(n, handles.as_ptr(), 0, INFINITE, QS_ALLINPUT);
            if watching && r == WAIT_OBJECT_0 {
                FindNextChangeNotification(change);
                // Saves come in bursts (tmp, bak, rename): reload once, shortly after.
                SetTimer(hwnd, TIMER_RELOAD, 250, None);
                continue;
            }
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
