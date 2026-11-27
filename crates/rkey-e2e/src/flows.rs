// SPDX-License-Identifier: GPL-3.0-or-later
//! The flows. Each returns Ok, Err("why it failed") or Err("SKIP: why").

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rkey_core::status::RegState;
use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteTreeW, RegSetKeyValueW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, RegisterHotKey, SendInput,
    UnregisterHotKey, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, ES_MULTILINE, GetMessageW, GetWindowTextW,
    MSG, PostMessageW, SW_SHOWNORMAL, SendMessageW, SetCursorPos, SetForegroundWindow, ShowWindow,
    TranslateMessage, WM_CLOSE, WM_NCHITTEST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use crate::harness::{Instance, rect_of, wait_until, window_of};

type R = Result<(), String>;

fn check(cond: bool, msg: impl Into<String>) -> R {
    if cond { Ok(()) } else { Err(msg.into()) }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// The test hotkeys: Ctrl+Alt+Shift+F13 and up, which nobody uses day to day.
const VK_F13: u16 = 0x7C;
fn test_keys(n: u16) -> String {
    format!("Ctrl+Alt+Shift+F{}", 13 + n)
}

fn base_config(dir: &std::path::Path) -> String {
    let marker = dir.join("b1.txt");
    format!(
        r#"version = 1

[settings]
settings_hotkey = "Ctrl+Alt+Shift+F24"

[[hotkey]]
id = "hidden"
keys = "{k0}"
action = {{ type = "run", command = 'echo fired> "{marker}"', hidden = true }}

[[hotkey]]
id = "typed"
keys = "{k1}"
action = {{ type = "type_text", text = "rKey e2e {{date}}", method = "keys" }}

[[hotkey]]
id = "left"
keys = "{k2}"
action = {{ type = "window", op = "left" }}

[[hotkey]]
id = "center"
keys = "{k3}"
action = {{ type = "window", op = "center" }}
"#,
        k0 = test_keys(0),
        k1 = test_keys(1),
        k2 = test_keys(2),
        k3 = test_keys(3),
        marker = marker.display(),
    )
}

/// Presses Ctrl+Alt+Shift+F(13+n) for real.
fn press(n: u16) {
    let key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let mods = [VK_CONTROL, VK_MENU, VK_SHIFT];
    let mut v: Vec<INPUT> = mods.iter().map(|m| key(*m, false)).collect();
    v.push(key(VK_F13 + n, false));
    v.push(key(VK_F13 + n, true));
    v.extend(mods.iter().rev().map(|m| key(*m, true)));
    // SAFETY: v is a valid slice of INPUT.
    unsafe {
        SendInput(
            v.len() as u32,
            v.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
}

/// A plain Notepad-like test window (an EDIT control) on its own thread.
struct TestWindow {
    hwnd: HWND,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl TestWindow {
    fn open() -> TestWindow {
        let (tx, rx) = std::sync::mpsc::channel::<isize>();
        let thread = std::thread::spawn(move || {
            let class = wide("EDIT");
            let title = wide("rKey e2e test window");
            // SAFETY: a standard EDIT window owned by this thread, with a message loop.
            unsafe {
                let h = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE | ES_MULTILINE as u32,
                    200,
                    200,
                    800,
                    500,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                tx.send(h as isize).ok();
                ShowWindow(h, SW_SHOWNORMAL);
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        let hwnd = rx.recv().unwrap_or(0) as HWND;
        // SAFETY: plain call on our own window.
        unsafe { SetForegroundWindow(hwnd) };
        std::thread::sleep(Duration::from_millis(400));
        TestWindow {
            hwnd,
            thread: Some(thread),
        }
    }

    fn text(&self) -> String {
        let mut buf = [0u16; 512];
        // SAFETY: buf's length is passed.
        let n = unsafe { GetWindowTextW(self.hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // SAFETY: closes our own window; its thread's loop then ends.
        unsafe {
            PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        // SAFETY: harmless if already destroyed.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

// ---------- A: daemon ----------

fn daemon_ready(i: &Instance) -> bool {
    i.status()
        .is_some_and(|s| s.pid != 0 && i.daemon_pids().contains(&s.pid))
}

fn a1_starts(i: &Instance) -> R {
    i.write_config(&base_config(&i.dir));
    i.start_daemon();
    check(
        wait_until(Duration::from_secs(5), || daemon_ready(i)),
        "status.json didn't appear",
    )?;
    let s = i.status().unwrap();
    let registered = s
        .hotkeys
        .iter()
        .filter(|h| h.state == RegState::Registered)
        .count();
    check(
        registered == 4,
        format!(
            "expected 4 registered hotkeys, got {registered}: {:?}",
            s.hotkeys
        ),
    )
}

fn a2_single_instance(i: &Instance) -> R {
    i.start_daemon();
    std::thread::sleep(Duration::from_millis(1500));
    let n = i.daemon_pids().len();
    check(n == 1, format!("expected one rkey.exe, found {n}"))
}

fn a3_reload_on_edit(i: &Instance) -> R {
    let mut cfg = base_config(&i.dir);
    cfg.push_str(&format!(
        "\n[[hotkey]]\nid = \"added\"\nkeys = \"{}\"\naction = {{ type = \"desktop\" }}\n",
        test_keys(4)
    ));
    i.write_config(&cfg);
    check(
        wait_until(Duration::from_secs(3), || {
            i.status()
                .is_some_and(|s| s.state_of("added") == Some(RegState::Registered))
        }),
        "the new hotkey wasn't registered after editing config.toml",
    )
}

fn a4_broken_config(i: &Instance) -> R {
    i.write_config("this is [not toml");
    check(
        wait_until(Duration::from_secs(3), || {
            i.status().is_some_and(|s| s.config_error.is_some())
        }),
        "no config_error reported for a broken config.toml",
    )?;
    let s = i.status().unwrap();
    check(
        s.state_of("hidden") == Some(RegState::Registered),
        "the last good config should stay registered after a broken edit",
    )?;
    i.write_config(&base_config(&i.dir));
    check(
        wait_until(Duration::from_secs(3), || {
            i.status().is_some_and(|s| s.config_error.is_none())
        }),
        "config_error didn't clear after fixing config.toml",
    )
}

fn a5_pause_resume(i: &Instance) -> R {
    let (code, _, err) = i.cli(&["pause"]);
    check(code == 0, format!("rkey pause exited {code}: {err}"))?;
    check(
        wait_until(Duration::from_secs(2), || {
            i.status().is_some_and(|s| s.paused)
        }),
        "status didn't say paused",
    )?;
    let (code, _, _) = i.cli(&["resume"]);
    check(code == 0, "rkey resume failed")?;
    check(
        wait_until(Duration::from_secs(2), || {
            i.status()
                .is_some_and(|s| !s.paused && s.state_of("hidden") == Some(RegState::Registered))
        }),
        "hotkeys didn't come back after resume",
    )
}

fn a6_taken(i: &Instance) -> R {
    // Hold F18 ourselves first, as another program would.
    let id = 0x7E2E;
    // SAFETY: a thread-level hotkey (no window), released below.
    let held = unsafe {
        RegisterHotKey(
            std::ptr::null_mut(),
            id,
            0x1 | 0x2 | 0x4,
            (VK_F13 + 5) as u32,
        )
    } != 0;
    if !held {
        return Err("SKIP: couldn't hold Ctrl+Alt+Shift+F18 for the test".into());
    }
    let mut cfg = base_config(&i.dir);
    cfg.push_str(&format!(
        "\n[[hotkey]]\nid = \"taken\"\nkeys = \"{}\"\naction = {{ type = \"desktop\" }}\n",
        test_keys(5)
    ));
    i.write_config(&cfg);
    let ok = wait_until(Duration::from_secs(3), || {
        i.status()
            .is_some_and(|s| s.state_of("taken") == Some(RegState::Taken))
    });
    // SAFETY: releases the hotkey taken above.
    unsafe { UnregisterHotKey(std::ptr::null_mut(), id) };
    i.write_config(&base_config(&i.dir));
    check(
        ok,
        "a shortcut held by another program wasn't reported as taken",
    )
}

fn a7_quit(i: &Instance) -> R {
    let (code, _, _) = i.cli(&["quit"]);
    check(code == 0, "rkey quit failed")?;
    check(
        wait_until(Duration::from_secs(3), || i.daemon_pids().is_empty()),
        "rkey.exe didn't exit",
    )?;
    // Start it again for the flows after this one.
    i.start_daemon();
    check(
        wait_until(Duration::from_secs(5), || daemon_ready(i)),
        "rkey.exe didn't start again",
    )
}

// ---------- B: actions (real input) ----------

fn b1_hidden_command(i: &Instance) -> R {
    let marker = i.dir.join("b1.txt");
    let _ = std::fs::remove_file(&marker);
    press(0);
    check(
        wait_until(Duration::from_secs(5), || marker.is_file()),
        "the hidden command didn't run",
    )
}

fn b2_type_text(_i: &Instance) -> R {
    let w = TestWindow::open();
    press(1);
    let ok = wait_until(Duration::from_secs(5), || {
        w.text().starts_with("rKey e2e 20")
    });
    let got = w.text();
    check(
        ok,
        format!("typed text was {got:?}, expected \"rKey e2e <date>\""),
    )
}

fn b3_window_left(_i: &Instance) -> R {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    let w = TestWindow::open();
    press(2);
    std::thread::sleep(Duration::from_millis(900));
    let r = rect_of(w.hwnd);
    // SAFETY: MONITORINFO with cbSize set.
    let work = unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(w.hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
        mi.rcWork
    };
    let half = (work.right - work.left) / 2;
    let near = |a: i32, b: i32| (a - b).abs() <= 2;
    check(
        near(r.left, work.left)
            && near(r.top, work.top)
            && near(r.right, work.left + half)
            && near(r.bottom, work.bottom),
        format!(
            "window at {},{}–{},{}; expected the left half {},{}–{},{}",
            r.left,
            r.top,
            r.right,
            r.bottom,
            work.left,
            work.top,
            work.left + half,
            work.bottom
        ),
    )
}

// ---------- C: command line ----------

fn c1_version(i: &Instance) -> R {
    let (code, out, _) = i.cli(&["--version"]);
    check(
        code == 0 && out.starts_with("rkey "),
        format!("--version gave {code} {out:?}"),
    )
}

fn c2_check(i: &Instance) -> R {
    for (keys, level) in [
        ("Win+Alt+J", "ok"),
        ("Win+F", "warn"),
        ("Win+L", "bad"),
        ("F13", "bad"),
        ("Ctrl+E", "warn"),
    ] {
        let (code, out, _) = i.cli(&["check", keys, "--json"]);
        let v: Value = serde_json::from_str(out.trim())
            .map_err(|e| format!("check {keys}: {e} in {out:?}"))?;
        check(
            code == 0 && v["level"] == level,
            format!("check {keys}: expected {level}, got {v}"),
        )?;
    }
    let (code, _, _) = i.cli(&["check", "Ctrl+Banana"]);
    check(code == 2, "an unknown key should exit 2")
}

fn c3_list(i: &Instance) -> R {
    let (code, out, _) = i.cli(&["list", "--json"]);
    let v: Value = serde_json::from_str(out.trim()).map_err(|e| format!("{e} in {out:?}"))?;
    let ids: Vec<&str> = v
        .as_array()
        .map(|a| a.iter().filter_map(|h| h["id"].as_str()).collect())
        .unwrap_or_default();
    check(
        code == 0 && ids == ["hidden", "typed", "left", "center"],
        format!("list gave {ids:?}"),
    )
}

fn c4_import(i: &Instance) -> R {
    // A fake WinHotKey setup in the instance's own test key.
    let root = rkey_core::instance::winhotkey_test_key(&i.name);
    let entry = |code: &str, kind: u32, target: &str, desc: &str| {
        let key = wide(&format!("{root}\\{code}"));
        for (name, val) in [
            ("target", target),
            ("description", desc),
            ("params", ""),
            ("start", ""),
        ] {
            let (n, v) = (wide(name), wide(val));
            // SAFETY: null-terminated strings with their byte lengths.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    n.as_ptr(),
                    REG_SZ,
                    v.as_ptr() as *const _,
                    (v.len() * 2) as u32,
                )
            };
        }
        for (name, val) in [("type", kind), ("showMode", 1u32)] {
            let n = wide(name);
            // SAFETY: a 4-byte DWORD.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    n.as_ptr(),
                    REG_DWORD,
                    &val as *const u32 as *const _,
                    4,
                )
            };
        }
    };
    // Win+Alt+Y -> notepad; Win+Ctrl+F11 -> WinHotKey's own settings (skipped).
    entry(
        &(0x10000u32 | 0x8000 | 0x59).to_string(),
        0,
        r"C:\Windows\System32\notepad.exe",
        "Notepad",
    );
    entry(
        "82042",
        0,
        r"C:\Program Files (x86)\WinHotKey\WinHotKeyCfg.exe",
        "WinHotKey Configuration",
    );
    let result = (|| {
        let (code, out, _) = i.cli(&["import", "winhotkey", "--dry-run", "--json"]);
        let v: Value = serde_json::from_str(out.trim()).map_err(|e| format!("{e} in {out:?}"))?;
        check(
            code == 0 && v["found"] == 2 && v["new"] == 1,
            format!("dry run gave {v}"),
        )?;
        check(
            !i.read_config().contains("Notepad"),
            "--dry-run changed config.toml",
        )?;
        let (code, out, _) = i.cli(&["import", "winhotkey", "--json"]);
        let v: Value = serde_json::from_str(out.trim()).map_err(|e| format!("{e} in {out:?}"))?;
        check(
            code == 0 && v["added"] == json!(["Win+Alt+Y"]),
            format!("import gave {v}"),
        )?;
        check(
            v["winhotkey_itself"] == json!(["Win+Ctrl+F11"]),
            "WinHotKey's own shortcut should be skipped",
        )?;
        check(
            i.read_config().contains("Win+Alt+Y"),
            "the imported hotkey isn't in config.toml",
        )
    })();
    let k = wide(&format!(r"Software\rKey-e2e\{}", i.name));
    // SAFETY: deletes only the test key this flow made.
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, k.as_ptr()) };
    i.write_config(&base_config(&i.dir));
    result
}

fn c5_export_and_codes(i: &Instance) -> R {
    let (code, out, _) = i.cli(&["export"]);
    check(
        code == 0 && rkey_core::Config::from_toml(&out).is_ok(),
        "export isn't a valid config",
    )?;
    let (code, _, _) = i.cli(&["no-such-command"]);
    check(
        code == 2,
        format!("an unknown command exited {code}, expected 2"),
    )?;
    let (code, _, _) = i.cli(&["run", "no-such-id"]);
    check(
        code == 3 || code == 0,
        format!("run of a missing id exited {code}"),
    )?;
    let (code, out, _) = i.cli(&["path"]);
    check(
        code == 0 && std::path::Path::new(out.trim()) == i.dir,
        format!("path printed {out:?}, expected {}", i.dir.display()),
    )?;
    let (code, out, _) = i.cli(&["startup", "status", "--json"]);
    let v: Value = serde_json::from_str(out.trim()).map_err(|e| format!("{e} in {out:?}"))?;
    check(
        code == 0 && v["startup"].is_string(),
        format!("startup status gave {v}"),
    )
}

// ---------- D: the settings window ----------

fn ui_state(i: &mut Instance) -> Result<Value, String> {
    i.ui(json!({"cmd": "state"}))
}

fn d1_opens(i: &mut Instance) -> R {
    if !i.has_settings() {
        return Err("SKIP: rkey-settings.exe not found".into());
    }
    i.open_ui()?;
    let s = ui_state(i)?;
    let n = s["hotkeys"].as_array().map(Vec::len).unwrap_or(0);
    check(
        n == 4 && s["view"] == "list",
        format!("the window shows {n} hotkeys in view {}", s["view"]),
    )
}

fn d2_create(i: &mut Instance) -> R {
    let keys = test_keys(7);
    i.ui(json!({"cmd": "new"}))?;
    i.ui(json!({"cmd": "set_keys", "keys": keys}))?;
    i.ui(json!({"cmd": "set_kind", "kind": "Launch an application"}))?;
    i.ui(json!({"cmd": "set_text", "field": "path", "value": r"C:\Windows\System32\notepad.exe"}))?;
    i.ui(json!({"cmd": "set_text", "field": "name", "value": "Notepad (e2e)"}))?;
    let s = ui_state(i)?;
    check(
        s["editor"]["level"] == "warn" || s["editor"]["level"] == "ok",
        format!("verdict {}", s["editor"]),
    )?;
    let r = i.ui(json!({"cmd": "save"}))?;
    check(
        r["editor_open"] == false,
        "the editor stayed open after Save",
    )?;
    check(
        i.read_config().contains(&keys) && i.read_config().contains("Notepad (e2e)"),
        "config.toml doesn't have the new hotkey",
    )?;
    check(
        wait_until(Duration::from_secs(4), || {
            i.status().is_some_and(|s| {
                s.hotkeys
                    .iter()
                    .any(|h| h.keys == keys && h.state == RegState::Registered)
            })
        }),
        "the daemon didn't register the hotkey saved from the window",
    )
}

fn d3_clash(i: &mut Instance) -> R {
    i.ui(json!({"cmd": "new"}))?;
    i.ui(json!({"cmd": "set_keys", "keys": test_keys(0)}))?;
    let s = ui_state(i)?;
    check(
        s["editor"]["verdict"]
            .as_str()
            .unwrap_or("")
            .starts_with("Already used"),
        format!("duplicate keys gave {}", s["editor"]["verdict"]),
    )?;
    i.ui(json!({"cmd": "set_keys", "keys": "Win+L"}))?;
    let s = ui_state(i)?;
    check(
        s["editor"]["can_save"] == false && s["editor"]["level"] == "bad",
        format!("Win+L gave {}", s["editor"]),
    )?;
    i.ui(json!({"cmd": "save"}))?;
    let s = ui_state(i)?;
    check(!s["editor"].is_null(), "Save went through for Win+L")?;
    i.ui(json!({"cmd": "cancel"}))?;
    check(
        !i.read_config().contains("Win+L"),
        "Win+L ended up in config.toml",
    )
}

fn d4_toggle_remove_undo(i: &mut Instance) -> R {
    i.ui(json!({"cmd": "toggle", "id": "center"}))?;
    check(
        i.read_config().contains("enabled = false"),
        "toggling didn't save enabled = false",
    )?;
    i.ui(json!({"cmd": "toggle", "id": "center"}))?;
    check(
        !i.read_config().contains("enabled = false"),
        "toggling back didn't save",
    )?;
    // Remove asks first: Keep it leaves the hotkey alone.
    i.ui(json!({"cmd": "ask_remove", "id": "left"}))?;
    check(
        ui_state(i)?["confirm_remove"] == "left",
        "remove didn't ask first",
    )?;
    i.ui(json!({"cmd": "cancel"}))?;
    check(
        i.read_config().contains("id = \"left\"") && ui_state(i)?["confirm_remove"].is_null(),
        "Keep it removed the hotkey or left the dialog open",
    )?;
    i.ui(json!({"cmd": "ask_remove", "id": "left"}))?;
    i.ui(json!({"cmd": "confirm_remove"}))?;
    check(
        !i.read_config().contains("id = \"left\""),
        "remove didn't save",
    )?;
    i.ui(json!({"cmd": "undo"}))?;
    check(
        i.read_config().contains("id = \"left\""),
        "undo didn't bring the hotkey back",
    )
}

fn d5_view_and_theme(i: &mut Instance) -> R {
    i.ui(json!({"cmd": "view", "view": "keyboard"}))?;
    check(
        ui_state(i)?["view"] == "keyboard",
        "the keyboard view didn't open",
    )?;
    i.ui(json!({"cmd": "view", "view": "list"}))?;
    i.ui(json!({"cmd": "theme", "theme": "dark"}))?;
    check(
        ui_state(i)?["dark"] == true && i.read_config().contains("theme = \"dark\""),
        "dark mode didn't apply or save",
    )?;
    i.ui(json!({"cmd": "theme", "theme": "light"}))?;
    check(
        ui_state(i)?["dark"] == false && i.read_config().contains("theme = \"light\""),
        "light mode didn't apply or save",
    )
}

fn d6_title_bar_drag(i: &mut Instance) -> R {
    let pid = i.ui_pid().ok_or("the window isn't open")?;
    let hwnd = window_of(pid).ok_or("no visible window for rkey-settings")?;
    let r = rect_of(hwnd);
    // An empty spot of the title bar: a third of the way across, 16 px down.
    let pt = POINT {
        x: r.left + (r.right - r.left) / 3,
        y: r.top + 16,
    };
    // SAFETY: moves the real pointer there (the window answers hit tests from
    // where the pointer really is), then asks the window what's under it.
    let hit = unsafe {
        SetCursorPos(pt.x, pt.y);
        std::thread::sleep(Duration::from_millis(400));
        SendMessageW(
            hwnd,
            WM_NCHITTEST,
            0,
            ((pt.y as u32 as isize) << 16) | (pt.x as u16 as isize),
        )
    };
    check(
        hit == 2,
        format!("the title bar answered {hit}, expected 2 (HTCAPTION: draggable)"),
    )
}

fn d7_remembers_position(i: &mut Instance) -> R {
    let before = i.ui(json!({"cmd": "bounds"}))?;
    i.close_ui();
    check(
        wait_until(Duration::from_secs(3), || {
            i.dir.join("window.json").is_file()
        }),
        "window.json wasn't written on close",
    )?;
    i.open_ui()?;
    let after = i.ui(json!({"cmd": "bounds"}))?;
    let same = ["x", "y", "w", "h"].iter().all(|k| {
        (before[k].as_f64().unwrap_or(0.0) - after[k].as_f64().unwrap_or(-99.0)).abs() <= 2.0
    });
    check(same, format!("reopened at {after}, closed at {before}"))
}

// ---------- E: Store package ----------

fn e1_msix(i: &Instance, bin_dir: &std::path::Path) -> R {
    let repo = std::env::current_dir().map_err(|e| e.to_string())?;
    if !repo.join("tools/package_msix.py").is_file() {
        return Err("SKIP: run from the repo root to build the package".into());
    }
    let out = std::process::Command::new("python")
        .arg(repo.join("tools/package_msix.py"))
        .args(["0.0.1-e2e", "x64"])
        .arg(bin_dir)
        .output()
        .map_err(|e| format!("SKIP: python: {e}"))?;
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    if text.contains("not found: install the Windows SDK") {
        return Err("SKIP: Windows SDK not installed".into());
    }
    let pkg = repo.join("dist/rKey_0.0.1-e2e_x64.msix");
    let ok = out.status.success() && pkg.is_file();
    let _ = std::fs::remove_file(&pkg);
    let _ = i;
    check(ok, format!("package_msix.py failed: {text}"))
}

// ---------- runner ----------

pub fn run(args: Vec<String>) -> i32 {
    let mut bin_dir = PathBuf::from(r"target\release");
    let mut only: Option<Vec<String>> = None;
    let (mut real_input, mut keep) = (false, false);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bin-dir" => bin_dir = it.next().map(PathBuf::from).unwrap_or(bin_dir),
            "--only" => {
                only = it
                    .next()
                    .map(|s| s.split(',').map(|x| x.trim().to_uppercase()).collect())
            }
            "--real-input" => real_input = true,
            "--keep" => keep = true,
            _ => {
                eprintln!(
                    "usage: rkey-e2e [--bin-dir DIR] [--only A,B,C,D,E] [--real-input] [--keep]"
                );
                return 2;
            }
        }
    }
    let wants = |g: &str| {
        only.as_ref().is_none_or(|o| {
            o.iter()
                .any(|x| g.starts_with(x.as_str()) || x.starts_with(g))
        })
    };
    let mut inst = match Instance::new(&bin_dir, keep) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("can't set up the test instance: {e}");
            return 1;
        }
    };
    println!(
        "rKey e2e · instance {} · {}\n",
        inst.name,
        inst.dir.display()
    );

    let (mut passed, mut failed, mut skipped) = (0, 0, 0);
    let mut report = |id: &str, title: &str, r: R, t: Duration| match &r {
        Ok(()) => {
            passed += 1;
            println!("  PASS  {id:<3} {title} ({} ms)", t.as_millis());
        }
        Err(e) if e.starts_with("SKIP") => {
            skipped += 1;
            println!(
                "  SKIP  {id:<3} {title}: {}",
                e.trim_start_matches("SKIP: ")
            );
        }
        Err(e) => {
            failed += 1;
            println!("  FAIL  {id:<3} {title}: {e}");
        }
    };
    macro_rules! flow {
        ($id:literal, $title:literal, $f:expr) => {
            if wants($id) {
                let t = Instant::now();
                let r = $f;
                report($id, $title, r, t.elapsed());
            }
        };
    }

    // A needs to run first: it starts the daemon the others use.
    flow!(
        "A1",
        "the daemon starts and registers its hotkeys",
        a1_starts(&inst)
    );
    if !wants("A1") {
        inst.write_config(&base_config(&inst.dir));
        inst.start_daemon();
        wait_until(Duration::from_secs(5), || daemon_ready(&inst));
    }
    flow!(
        "A2",
        "a second start keeps one daemon",
        a2_single_instance(&inst)
    );
    flow!(
        "A3",
        "editing config.toml reloads it",
        a3_reload_on_edit(&inst)
    );
    flow!(
        "A4",
        "a broken config keeps the last good one",
        a4_broken_config(&inst)
    );
    flow!("A5", "pause and resume", a5_pause_resume(&inst));
    flow!(
        "A6",
        "a shortcut another program holds shows as taken",
        a6_taken(&inst)
    );
    flow!("A7", "quit, and start again", a7_quit(&inst));

    if real_input {
        flow!(
            "B1",
            "a hotkey runs a hidden command",
            b1_hidden_command(&inst)
        );
        flow!("B2", "a hotkey types text with {date}", b2_type_text(&inst));
        flow!(
            "B3",
            "a hotkey snaps the window to the left half",
            b3_window_left(&inst)
        );
    } else if wants("B") {
        report(
            "B",
            "real key presses",
            Err("SKIP: pass --real-input (it presses keys and moves a test window)".into()),
            Duration::ZERO,
        );
    }

    flow!("C1", "rkey --version", c1_version(&inst));
    flow!(
        "C2",
        "rkey check: free, Windows', reserved, no modifier",
        c2_check(&inst)
    );
    flow!("C3", "rkey list --json", c3_list(&inst));
    flow!(
        "C4",
        "rkey import winhotkey (dry run, import, skips WinHotKey's own)",
        c4_import(&inst)
    );
    flow!(
        "C5",
        "export, path, startup status, exit codes",
        c5_export_and_codes(&inst)
    );

    if wants("D") {
        let t = Instant::now();
        let opened = d1_opens(&mut inst);
        let skip_rest = opened.is_err();
        report(
            "D1",
            "the window opens and lists the hotkeys",
            opened,
            t.elapsed(),
        );
        if !skip_rest {
            flow!(
                "D2",
                "New hotkey, record, choose an app, Save",
                d2_create(&mut inst)
            );
            flow!(
                "D3",
                "clash warnings, and Save refuses Win+L",
                d3_clash(&mut inst)
            );
            flow!(
                "D4",
                "toggle, remove and undo",
                d4_toggle_remove_undo(&mut inst)
            );
            flow!(
                "D5",
                "keyboard view, dark and light mode",
                d5_view_and_theme(&mut inst)
            );
            if real_input {
                flow!(
                    "D6",
                    "the title bar is draggable",
                    d6_title_bar_drag(&mut inst)
                );
            }
            flow!(
                "D7",
                "the window reopens where it was",
                d7_remembers_position(&mut inst)
            );
        }
    }

    flow!(
        "E1",
        "the Microsoft Store package builds",
        e1_msix(&inst, &bin_dir)
    );

    println!("\n{passed} passed, {failed} failed, {skipped} skipped");
    drop(inst);
    if failed > 0 { 1 } else { 0 }
}
