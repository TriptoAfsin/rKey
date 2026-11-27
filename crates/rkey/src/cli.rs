// SPDX-License-Identifier: GPL-3.0-or-later
//! `rkey <command>`: for people at a terminal, scripts and AI agents.
//! Every command that prints something can print JSON with `--json`.
//!
//! Exit codes: 0 ok, 1 failed, 2 wrong usage, 3 not found.

use std::io::Write;

use rkey_core::config::Config;
use rkey_core::conflict;
use rkey_core::paths::{self, CONFIG_FILE, STATUS_FILE};
use rkey_core::status::DaemonStatus;
use rkey_core::winhotkey;
use serde_json::json;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

use crate::win::{self, actions, registry, startup, window_ops};

const HELP: &str = "rKey: global hotkeys for Windows.

Usage:
  rkey                              Start rKey (tray icon and hotkeys)
  rkey list [--json]                List your hotkeys and whether each works
  rkey run <id>                     Run a hotkey's action now
  rkey check <keys> [--json]        Is a shortcut free? e.g. rkey check Win+Alt+K
  rkey reload | pause | resume | quit
                                    Tell the running rKey what to do
  rkey settings                     Open the rKey window
  rkey import winhotkey [--json]    Copy your WinHotKey hotkeys into rKey
  rkey import winhotkey --dry-run   How many would be imported, without changing anything
  rkey export                       Print config.toml
  rkey startup enable [--elevated]  Start rKey at sign-in (--elevated: work in admin windows too)
  rkey startup enable --service [--elevated]
                                    Use the rKey Windows service instead: it starts rKey
                                    for whoever signs in and restarts it if it stops
  rkey startup disable
  rkey startup status [--json]
  rkey capture [--json]             Click a window; prints its position for a custom position
  rkey path                         Print the folder rKey keeps its files in
  rkey --version

Exit codes: 0 ok, 1 failed, 2 wrong usage, 3 not found.
";

fn attach_console() {
    // SAFETY: attaches to the terminal that started us, if any, so println
    // reaches it. rkey.exe is a GUI program, so it has no console of its own.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

fn out(s: &str) {
    let mut o = std::io::stdout();
    let _ = writeln!(o, "{s}");
    let _ = o.flush();
}

fn err(s: &str) {
    let mut e = std::io::stderr();
    let _ = writeln!(e, "rkey: {s}");
    let _ = e.flush();
}

fn load() -> Result<Config, String> {
    let path = paths::current_data_dir().join(CONFIG_FILE);
    match std::fs::read_to_string(&path) {
        Ok(t) => Config::from_toml(&t).map_err(|e| e.to_string()),
        Err(_) => Ok(Config::default()),
    }
}

fn save(cfg: &Config) -> Result<(), String> {
    let path = paths::current_data_dir().join(CONFIG_FILE);
    paths::save_atomic(&path, &cfg.to_toml())
        .map_err(|e| format!("couldn't save {}: {e}", path.display()))
}

fn status() -> Option<DaemonStatus> {
    let t = std::fs::read_to_string(paths::current_data_dir().join(STATUS_FILE)).ok()?;
    DaemonStatus::from_json(&t)
}

pub fn run(args: &[String]) -> i32 {
    attach_console();
    let json = args.iter().any(|a| a == "--json");
    let rest: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    match rest.as_slice() {
        ["--help" | "-h" | "help"] => {
            out(HELP);
            0
        }
        ["--version" | "-V"] => {
            out(&format!("rkey {}", env!("CARGO_PKG_VERSION")));
            0
        }
        ["path"] => {
            out(&paths::current_data_dir().display().to_string());
            0
        }
        ["list"] => list(json),
        ["run", id] => run_hotkey(id),
        ["check", keys] => check(keys, json),
        [cmd @ ("reload" | "pause" | "resume" | "quit" | "settings")] => {
            if win::send_to_daemon(cmd) {
                0
            } else if *cmd == "settings" {
                win::daemon::open_settings();
                0
            } else {
                err("rKey isn't running. Start it with: rkey");
                3
            }
        }
        ["import", "winhotkey"] => import(json),
        ["import", "winhotkey", "--dry-run"] => import_dry_run(json),
        ["export"] => match load() {
            Ok(cfg) => {
                out(&cfg.to_toml());
                0
            }
            Err(e) => {
                err(&e);
                1
            }
        },
        ["startup", "enable"] => startup_set(startup::Startup::On, json),
        ["startup", "enable", "--elevated"] => startup_set(startup::Startup::Elevated, json),
        ["startup", "enable", "--service"] => startup_set(startup::Startup::Service, json),
        ["startup", "enable", "--service", "--elevated"]
        | ["startup", "enable", "--elevated", "--service"] => {
            startup_set(startup::Startup::ServiceElevated, json)
        }
        ["startup", "disable"] => startup_set(startup::Startup::Off, json),
        ["startup", "status"] => {
            let s = startup::status();
            if json {
                out(&json!({ "startup": s.as_str() }).to_string());
            } else {
                out(s.describe());
            }
            0
        }
        // Internal: the elevated half of `startup enable/disable`.
        ["startup", "apply", mode] => match startup::parse(mode) {
            Some(m) => match startup::apply(m) {
                Ok(()) => 0,
                Err(e) => {
                    err(&e);
                    1
                }
            },
            None => 2,
        },
        // What Windows runs for the rKey service (service.rs).
        ["service", "run"] => win::service::run(false),
        ["service", "run", "--elevated"] => win::service::run(true),
        // Setup runs this (as admin) after an update, so the service runs the new code.
        ["service", "restart"] => match win::service::restart() {
            Ok(()) => 0,
            Err(e) => {
                err(&e);
                1
            }
        },
        ["capture"] => capture(json),
        _ => {
            err("unknown command. Run rkey --help for the list.");
            2
        }
    }
}

fn list(json: bool) -> i32 {
    let cfg = match load() {
        Ok(c) => c,
        Err(e) => {
            err(&e);
            return 1;
        }
    };
    let st = status();
    let rows: Vec<_> = cfg
        .hotkeys
        .iter()
        .map(|h| {
            let state = st.as_ref().and_then(|s| s.state_of(&h.id));
            let verdict = conflict::check_saved(h, &cfg);
            (h, state, verdict)
        })
        .collect();
    if json {
        let v: Vec<_> = rows
            .iter()
            .map(|(h, state, verdict)| {
                json!({
                    "id": h.id,
                    "keys": h.keys.to_string(),
                    "name": h.display_name(),
                    "action": h.action.kind().short(),
                    "target": h.action.target(),
                    "enabled": h.enabled,
                    "only_in": h.only_in,
                    "state": state.map(|s| format!("{s:?}").to_lowercase()),
                    "warning": verdict.flags_row().then(|| verdict.message()),
                })
            })
            .collect();
        out(&serde_json::to_string_pretty(&v).unwrap_or_default());
    } else if rows.is_empty() {
        out("No hotkeys yet. Open the rKey window to add one: rkey settings");
    } else {
        for (h, state, verdict) in rows {
            let mark = match state {
                Some(rkey_core::status::RegState::Taken) => "  (taken by another program)",
                _ if !h.enabled => "  (off)",
                _ => "",
            };
            let warn = if verdict.flags_row() {
                format!("  ! {}", verdict.message())
            } else {
                String::new()
            };
            out(&format!(
                "{:<20} {:<28} {}{mark}{warn}",
                h.keys,
                h.display_name(),
                h.action.target()
            ));
        }
    }
    0
}

fn run_hotkey(id: &str) -> i32 {
    // Prefer the running daemon: it may have admin rights this terminal lacks.
    if win::send_to_daemon(&format!("run:{id}")) {
        return 0;
    }
    let cfg = match load() {
        Ok(c) => c,
        Err(e) => {
            err(&e);
            return 1;
        }
    };
    let Some(h) = cfg.get(id) else {
        err(&format!("no hotkey with the id \"{id}\". See: rkey list"));
        return 3;
    };
    match actions::run(&h.action) {
        Ok(()) => 0,
        Err(e) => {
            err(&e);
            1
        }
    }
}

fn check(keys: &str, json: bool) -> i32 {
    let chord = match keys.parse() {
        Ok(c) => c,
        Err(e) => {
            err(&format!("{e}"));
            return 2;
        }
    };
    let cfg = load().unwrap_or_default();
    let v = conflict::check(Some(chord), &[], &cfg, None);
    if json {
        out(&json!({
            "keys": chord.to_string(),
            "level": format!("{:?}", v.level()).to_lowercase(),
            "message": v.message(),
        })
        .to_string());
    } else {
        out(&format!("{chord}: {}", v.message()));
    }
    0
}

fn import(json: bool) -> i32 {
    let entries = registry::winhotkey_entries();
    if entries.is_empty() {
        if json {
            out(&json!({ "added": [], "found": 0 }).to_string());
        } else {
            out("No WinHotKey hotkeys found for this user.");
        }
        return 3;
    }
    let mut cfg = match load() {
        Ok(c) => c,
        Err(e) => {
            err(&e);
            return 1;
        }
    };
    let r = winhotkey::import(&mut cfg, &entries);
    if !r.added.is_empty() {
        if let Err(e) = save(&cfg) {
            err(&e);
            return 1;
        }
        win::send_to_daemon("reload");
    }
    if json {
        out(&json!({
            "found": entries.len(),
            "added": r.added,
            "already_there": r.skipped_existing,
            "winhotkey_itself": r.skipped_winhotkey_itself,
            "unreadable": r.skipped_unreadable,
        })
        .to_string());
    } else {
        out(&format!(
            "Imported {} of {} WinHotKey hotkeys.",
            r.added.len(),
            entries.len()
        ));
        if !r.skipped_existing.is_empty() {
            out(&format!(
                "Already in rKey: {}",
                r.skipped_existing.join(", ")
            ));
        }
        if !r.skipped_winhotkey_itself.is_empty() {
            out(
                "Skipped WinHotKey's own settings shortcut: rKey opens its settings with Win+Ctrl+F11.",
            );
        }
        for u in &r.skipped_unreadable {
            out(&format!("Couldn't read: {u}"));
        }
        if !r.added.is_empty() {
            out(
                "Turn off WinHotKey's \"Run on Windows startup\" so the two don't fight over the same keys.",
            );
        }
    }
    0
}

/// Counts what an import would add, without saving anything.
fn import_dry_run(json: bool) -> i32 {
    let entries = registry::winhotkey_entries();
    let mut cfg = load().unwrap_or_default();
    let r = winhotkey::import(&mut cfg, &entries);
    if json {
        out(&json!({ "found": entries.len(), "new": r.added.len(), "keys": r.added }).to_string());
    } else {
        out(&format!(
            "{} of {} WinHotKey hotkeys would be imported.",
            r.added.len(),
            entries.len()
        ));
    }
    0
}

fn startup_set(mode: startup::Startup, json: bool) -> i32 {
    match startup::set(mode) {
        Ok(s) => {
            if json {
                out(&json!({ "startup": s.as_str() }).to_string());
            } else {
                out(s.describe());
            }
            0
        }
        Err(e) => {
            err(&e);
            1
        }
    }
}

/// Waits (up to 20 s) for the user to click a window other than the one in
/// front now, then prints where it is.
fn capture(json: bool) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    if !json {
        out("Click the window you want to capture…");
    }
    // SAFETY: plain query.
    let start = unsafe { GetForegroundWindow() };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(60));
        // SAFETY: plain query.
        let now = unsafe { GetForegroundWindow() };
        if now != start
            && !now.is_null()
            && let Some(w) = window_ops::target_window()
        {
            let c = window_ops::capture(w);
            let exe = crate::win::process::window_exe_name(w).unwrap_or_default();
            if json {
                out(
                    &json!({ "x": c.x, "y": c.y, "w": c.w, "h": c.h, "dpi": c.dpi, "exe": exe })
                        .to_string(),
                );
            } else {
                out(&format!(
                    "{exe}: {}, {} at {} x {} (dpi {})",
                    c.x, c.y, c.w, c.h, c.dpi
                ));
            }
            return 0;
        }
    }
    err("no window was clicked in 20 seconds.");
    3
}
