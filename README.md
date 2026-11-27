<p align="center"><img src="assets/icon/rkey.svg" width="96" alt="rKey icon"></p>

<h1 align="center">rKey</h1>

<p align="center">Global hotkeys for Windows. A modern, lighter replacement for WinHotKey, written in Rust.</p>

---

Press a key combination anywhere in Windows and rKey launches an app, opens a file, folder or web page, types text, or moves and resizes the window you're in. Everything WinHotKey does, plus a key recorder, conflict warnings, app-specific hotkeys, light and dark mode, and a command line.

> **Status:** early development. Nothing to download yet.

## How light is it?

rKey is two programs. `rkey.exe` stays running and does the work; it has no UI framework at all. `rkey-settings.exe` is the window you edit hotkeys in, and it exits when you close it, so it uses no memory the rest of the time.

<!-- perf:start -->
| Idle, 16 hotkeys registered | rKey | WinHotKey 0.70 |
|---|---|---|
| Memory (Task Manager's "Memory", private working set) | not measured yet | 1,444 KB |
| Private bytes | not measured yet | 2,788 KB |
| CPU while idle | not measured yet | 0 % |
| Size of the program that stays running | not measured yet | 470 KB (`WinHotKey.exe`; the settings program is another 940 KB) |

*An early prototype of the daemon (three hotkeys) measured 24 KB of private working set and 1,056 KB of private bytes next to WinHotKey on the same Windows 11 machine, on 27 November 2026. The table fills in from `tools/bench.ps1` with each release.*
<!-- perf:end -->

Every number here comes from [`tools/bench.ps1`](tools/bench.ps1), which starts each program with the same hotkeys, waits for it to settle, and reads Windows' own counters. Full runs are in [docs/perf](docs/perf).

## Features

**Everything from WinHotKey**

- Alt, Ctrl, Shift and Windows with any key
- Launch an app with arguments, a start-in folder, and normal, minimised or maximised windows
- Open a file or a folder
- Type text, as keystrokes or pasted
- Maximise, minimise, restore or toggle the current window
- See Windows' built-in shortcuts in the list
- Start with Windows, tray icon
- **Imports your WinHotKey hotkeys** in one click

**And more**

- Press the shortcut to record it instead of ticking boxes
- Warns before you save when a shortcut clashes with another hotkey, a Windows key, or another program
- Turn hotkeys off without deleting them
- Hotkeys that only work in one app
- Open a web page, run a command hidden, switch to an app that's already open
- Window actions: centre, snap, move to the next monitor, always on top, set a size
- Volume and media keys
- Text snippets with `{date}`, `{time}` and `{clipboard}`
- Works in admin windows too, with an optional elevated start-up task (no UAC prompt at each sign-in)
- Light and dark mode, following Windows, using your Windows accent colour
- Search and groups
- A command line for scripts and AI agents: `rkey list --json`, `rkey run <id>`, `rkey import winhotkey`

## Built with

- [Rust](https://www.rust-lang.org/)
- [`windows-sys`](https://crates.io/crates/windows-sys) for the daemon: Win32 directly, nothing in between
- [GPUI](https://www.gpui.rs/), the GPU UI framework from the Zed editor, for the settings window

## Licence

[GPL-3.0-or-later](LICENSE). rKey is free software: you can change it and share it under the terms of the GNU General Public License, version 3 or later.
