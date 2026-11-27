// SPDX-License-Identifier: GPL-3.0-or-later
//! The isolated rKey instance the flows run against, and Win32 helpers.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rkey_core::status::DaemonStatus;
use serde_json::Value;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
};
use windows_sys::core::BOOL;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Instance {
    pub name: String,
    pub dir: PathBuf,
    pub rkey: PathBuf,
    pub settings: PathBuf,
    pub keep: bool,
    /// Every rkey.exe started, reaped when the instance is dropped.
    daemons: std::cell::RefCell<Vec<Child>>,
    ui: Option<(Child, BufReader<TcpStream>, TcpStream)>,
}

pub fn wait_until(timeout: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    f()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Process ids running exactly this exe.
pub fn pids_of(exe: &Path) -> Vec<u32> {
    let want = exe.to_string_lossy().to_lowercase();
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut out = Vec::new();
    // SAFETY: the snapshot is checked and closed; dwSize is set before the first call.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e) != 0;
        while more {
            if from_wide(&e.szExeFile).to_lowercase() == name {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
                        != 0
                        && String::from_utf16_lossy(&buf[..len as usize]).to_lowercase() == want
                    {
                        out.push(e.th32ProcessID);
                    }
                    CloseHandle(h);
                }
            }
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

pub fn kill_all(exe: &Path) {
    for pid in pids_of(exe) {
        // SAFETY: opens, terminates and closes a process we started (same exe path).
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
}

struct FindWin {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn find_visible(hwnd: HWND, lp: LPARAM) -> BOOL {
    // SAFETY: lp is the &mut FindWin passed below, alive during EnumWindows.
    let f = unsafe { &mut *(lp as *mut FindWin) };
    let mut pid = 0;
    // SAFETY: plain queries on a window EnumWindows gave us.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == f.pid && unsafe { IsWindowVisible(hwnd) } != 0 {
        f.found = hwnd;
        return 0;
    }
    1
}

/// The visible top-level window of a process.
pub fn window_of(pid: u32) -> Option<HWND> {
    let mut f = FindWin {
        pid,
        found: std::ptr::null_mut(),
    };
    // SAFETY: find_visible uses lp only as &mut FindWin during the call.
    unsafe { EnumWindows(Some(find_visible), &mut f as *mut FindWin as LPARAM) };
    (!f.found.is_null()).then_some(f.found)
}

pub fn rect_of(hwnd: HWND) -> RECT {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: r is the RECT this attribute writes.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut RECT as *mut _,
            16,
        );
    }
    r
}

impl Instance {
    /// A fresh portable folder with copies of the two programs.
    pub fn new(bin_dir: &Path, keep: bool) -> Result<Instance, String> {
        let name = format!("e2e{}", std::process::id());
        let dir = std::env::temp_dir().join(format!("rkey-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let rkey = dir.join("rkey.exe");
        let settings = dir.join("rkey-settings.exe");
        std::fs::copy(bin_dir.join("rkey.exe"), &rkey).map_err(|e| format!("rkey.exe: {e}"))?;
        let _ = std::fs::copy(bin_dir.join("rkey-settings.exe"), &settings);
        // An empty config.toml beside rkey.exe: portable mode, data stays here.
        std::fs::write(dir.join("config.toml"), "version = 1\n").map_err(|e| e.to_string())?;
        Ok(Instance {
            name,
            dir,
            rkey,
            settings,
            keep,
            daemons: Default::default(),
            ui: None,
        })
    }

    pub fn config_path(&self) -> PathBuf {
        self.dir.join("config.toml")
    }

    pub fn write_config(&self, text: &str) {
        std::fs::write(self.config_path(), text).expect("config writes");
    }

    pub fn read_config(&self) -> String {
        std::fs::read_to_string(self.config_path()).unwrap_or_default()
    }

    pub fn status(&self) -> Option<DaemonStatus> {
        let t = std::fs::read_to_string(self.dir.join("status.json")).ok()?;
        DaemonStatus::from_json(&t)
    }

    fn command(&self, exe: &Path) -> Command {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(exe);
        c.current_dir(&self.dir)
            .env("RKEY_INSTANCE", &self.name)
            .creation_flags(CREATE_NO_WINDOW);
        c
    }

    /// `rkey.exe <args>`: exit code and what it printed.
    pub fn cli(&self, args: &[&str]) -> (i32, String, String) {
        let out = self
            .command(&self.rkey)
            .args(args)
            .output()
            .expect("rkey.exe runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    pub fn start_daemon(&self) {
        let child = self.command(&self.rkey).spawn().expect("rkey.exe starts");
        self.daemons.borrow_mut().push(child);
    }

    pub fn daemon_pids(&self) -> Vec<u32> {
        pids_of(&self.rkey)
    }

    // ---------- the settings window ----------

    pub fn has_settings(&self) -> bool {
        self.settings.is_file()
    }

    /// Starts the window and connects to its e2e channel.
    pub fn open_ui(&mut self) -> Result<(), String> {
        let port_file = self.dir.join("e2e-port.txt");
        let _ = std::fs::remove_file(&port_file);
        let child = self
            .command(&self.settings)
            .spawn()
            .map_err(|e| e.to_string())?;
        if !wait_until(Duration::from_secs(20), || port_file.is_file()) {
            kill_all_settings(self);
            return Err("SKIP: the window has no e2e channel (build rkey-settings with --features e2e), or it couldn't start (no GPU?)".into());
        }
        let port = std::fs::read_to_string(&port_file).map_err(|e| e.to_string())?;
        let stream = TcpStream::connect((
            "127.0.0.1",
            port.trim().parse::<u16>().map_err(|e| e.to_string())?,
        ))
        .map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(Duration::from_secs(15))).ok();
        let reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        self.ui = Some((child, reader, stream));
        Ok(())
    }

    /// Sends one request to the window and returns its answer.
    pub fn ui(&mut self, req: Value) -> Result<Value, String> {
        let (_, reader, stream) = self.ui.as_mut().ok_or("the window isn't open")?;
        writeln!(stream, "{req}").map_err(|e| e.to_string())?;
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| e.to_string())?;
        let v: Value =
            serde_json::from_str(&line).map_err(|e| format!("bad reply {line:?}: {e}"))?;
        if v["ok"] != Value::Bool(true) {
            return Err(format!("{req} -> {v}"));
        }
        Ok(v)
    }

    pub fn ui_pid(&self) -> Option<u32> {
        self.ui.as_ref().map(|(c, _, _)| c.id())
    }

    /// Closes the window the way the close button does (WM_CLOSE).
    pub fn close_ui(&mut self) {
        if self.ui.is_some() {
            if let Some(h) = self.ui_pid().and_then(window_of) {
                // SAFETY: posts WM_CLOSE to the test instance's own window.
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        h,
                        windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                        0,
                        0,
                    )
                };
            } else {
                let _ = self.ui(serde_json::json!({"cmd": "quit"}));
            }
            if let Some((mut child, _, _)) = self.ui.take() {
                let _ = wait_until(Duration::from_secs(5), || {
                    child.try_wait().ok().flatten().is_some()
                });
                let _ = child.kill();
            }
        }
    }
}

fn kill_all_settings(i: &Instance) {
    kill_all(&i.settings);
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.close_ui();
        let _ = self.cli(&["quit"]);
        std::thread::sleep(Duration::from_millis(300));
        kill_all(&self.rkey);
        kill_all(&self.settings);
        for mut c in self.daemons.borrow_mut().drain(..) {
            let _ = c.kill();
            let _ = c.wait();
        }
        if !self.keep {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}
