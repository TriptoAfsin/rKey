<p align="center"><img src="assets/icon/rkey.svg" width="96" alt="rKey icon"></p>

<h1 align="center">rKey</h1>

<p align="center">Global hotkeys for Windows. A modern, lighter replacement for WinHotKey, written in Rust.</p>

<p align="center">
  <a href="https://github.com/TriptoAfsin/rKey/releases/latest"><img src="https://img.shields.io/github/v/release/TriptoAfsin/rKey?style=flat-square&label=download" alt="Download"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/TriptoAfsin/rKey?style=flat-square" alt="Licence"></a>
</p>

---

Press a key combination anywhere in Windows and rKey launches an app, opens a file, folder or web page, types text, or moves and resizes the window you're in. Everything WinHotKey does, plus a key recorder, clash warnings, window positions, app-specific hotkeys, light and dark mode, and a command line.

## Install

Download from the [latest release](https://github.com/TriptoAfsin/rKey/releases/latest):

| You have | Download |
|---|---|
| Windows 10 or 11 on Intel or AMD | `rKey_<version>_x64_setup.exe` |
| Windows 11 on Arm (Snapdragon) | `rKey_<version>_arm64_setup.exe` |
| Either, without installing | `rKey_<version>_<x64 or arm64>_portable.zip` |

**Installer.** It installs rKey to `C:\Program Files\rKey`, so Windows asks for administrator rights once. Your hotkeys stay yours, in `%APPDATA%\rKey`. On a first install it can start rKey when you sign in and import your WinHotKey hotkeys; both are ticked by default. Its last page has **Open rKey**, which opens the window; the hotkeys start either way.

**Updating.** Run the new installer over the old one, even while rKey is running. It stops rKey (and the rKey service, if you use it), replaces it and starts it again, the same way it started before. Versions up to 0.1.5 installed to `%LOCALAPPDATA%\Programs\rKey`; the installer moves those to Program Files and keeps your hotkeys and settings.

**Portable zip.** Unzip it anywhere (a USB stick works) and run `rkey.exe`. The `config.toml` beside it keeps your hotkeys in that folder instead of in `%APPDATA%\rKey`.

**"Windows protected your PC"?** The downloads aren't code-signed yet, so SmartScreen may warn you. Choose **More info**, then **Run anyway**. You can check any file against the SHA-256 checksums at the end of the release notes.

### First run

1. rKey sits in the tray, next to the clock. Double-click its icon, or press **Win + Ctrl + F11**, to open the rKey window. Closing the window leaves rKey in the tray, and a notification says so (you can turn that off in Settings).
2. Coming from WinHotKey? Quit it and turn off its *Run on Windows startup*, or the two will fight over the same keys. rKey shows a warning sign next to any shortcut another program still holds.
3. Choose **New hotkey**, press the keys you want, pick what rKey should do, and save. It works straight away.

**How rKey starts** is in Settings (the gear), under *Starts with Windows*:

- **When I sign in** (the default): the small `rkey.exe` starts when you sign in. No admin rights needed.
- **When I sign in, with admin rights**: hotkeys also type into and move admin windows. Windows asks for admin rights once, never at sign-in.
- **As a Windows service** (with or without admin rights): the rKey service starts with Windows, starts rKey for whoever signs in, and starts it again within a second if it ever stops, even after **Exit**. The tray menu then says *Started by the rKey service* and offers **Restart rKey**. You'll find it in Services as *rKey hotkeys*, and it notes what it does in `C:\ProgramData\rKey\service.log`.

The hotkeys themselves always run in your session, because Windows only gives the keyboard to programs on your desktop; the service is what keeps them running.

To uninstall, use Windows Settings › Apps. Your hotkeys stay in `%APPDATA%\rKey` in case you come back.

## What it does

**Everything from WinHotKey**

- Alt, Ctrl, Shift and Windows with any key
- Launch an app with parameters, a start-in folder, and a normal, minimized or maximized window
- Open a document or a folder
- Type text, key by key or pasted
- Maximize, minimize, restore or toggle the current window
- Windows' own shortcuts listed, read-only
- Start with Windows, tray icon
- **Imports your WinHotKey hotkeys** in one click

**And more**

- Press the shortcut to record it instead of ticking boxes
- Warns before you save when a shortcut clashes with another of yours, a Windows shortcut, or a program that already holds it
- Window positions: halves, quarters, centre, next monitor, keep on top, close, or a **custom position captured from a real window**, adjusted for each monitor's scaling. Launched apps can open in a set position too
- A keyboard view that shows which keys are yours, Windows', or free, for each modifier
- Turn hotkeys off without deleting them, and hotkeys that only work in one app
- Removing a hotkey asks first, and you can undo it right after
- Open a web page, run a command hidden, switch to an app that's already open
- Volume and media keys
- Text with `{date}`, `{time}` and `{clipboard}`
- Light and dark mode, following Windows, with Windows' accent colour or one of seven others
- Interface size (90 to 125 %) and text size, for high-resolution screens or easier reading
- Smooth, quick motion in dialogs and views, off with one switch (or with Windows' *Animation effects*)
- A command line for scripts and AI agents (below)

## How light is it?

rKey is two programs. `rkey.exe` stays running and does the work, with no UI framework at all. `rkey-settings.exe` is the window you edit hotkeys in; it exits when you close it, so it uses no memory the rest of the time.

<!-- perf:start -->
| Idle, with hotkeys registered | rKey 0.1.0 | WinHotKey 0.70 |
|---|---|---|
| Private bytes (memory only this program uses) | 1,720 KB | 2,704 KB |
| CPU while idle | 0 % | 0 % |
| Handles | 143 | 280 |
| Size of the program that stays running | 790 KB | 470 KB (`WinHotKey.exe`) |
| The settings window | 104 MB while open, 0 once closed | 940 KB program, while open |

*Measured side by side by `tools/bench.ps1` on a Windows 11 desktop (AMD Ryzen 9 9900X) on 27 November 2026, 16 hotkeys each. Task Manager's "Memory" column is the private working set, which Windows trims the longer a program sits idle (WinHotKey read 1,444 KB one day and 20 KB after hours idle), so private bytes is the fair comparison. The settings window draws with the GPU, which costs memory while it's open; that is why it is a separate program.*
<!-- perf:end -->

Every number comes from [`tools/bench.ps1`](tools/bench.ps1), which starts each program with the same hotkeys, waits for it to settle, and reads Windows' own counters. Each release also measures its own build on GitHub's machines: the numbers are in its release notes and in [docs/perf](docs/perf).

## Command line

`rkey.exe` doubles as a command line. Add `--json` for output scripts and AI agents can read.

```text
rkey list --json              your hotkeys and whether each one works
rkey check Win+Alt+K          is a shortcut free?
rkey run <id>                 run a hotkey's action now
rkey import winhotkey         copy your WinHotKey hotkeys in
rkey pause | resume | reload  tell the running rKey what to do
rkey startup enable --elevated
rkey capture --json           click a window, get its position
rkey --help                   everything else
```

Exit codes: 0 ok, 1 failed, 2 wrong usage, 3 not found.

## Your hotkeys

They live in `%APPDATA%\rKey\config.toml`, a plain text file. rKey reloads it the moment it changes, so you can edit it by hand, keep it in a dotfiles repo, or copy it to another PC.

## Build it yourself

You need Rust (stable) and the Visual Studio Build Tools with the C++ workload.

```powershell
cargo build --release -p rkey -p rkey-settings
cargo test --workspace
```

The programs land in `target\release`. See [AGENTS.md](AGENTS.md) for how the code is laid out and [DESIGN.md](DESIGN.md) for the design.

## Built with

- [Rust](https://www.rust-lang.org/)
- [`windows-sys`](https://crates.io/crates/windows-sys) for `rkey.exe`: Win32 directly, nothing in between
- [GPUI](https://www.gpui.rs/), the GPU UI framework from the Zed editor, with [gpui-component](https://github.com/longbridge/gpui-component), for the settings window

## Why aren't the downloads signed?

Code signing costs money every year: Apple charges $99 a year, and Windows certificates usually cost more. rKey is free, so the downloads on GitHub aren't signed yet. If you'd rather be careful:

- **Windows:** get it from the [Microsoft Store](https://apps.microsoft.com/detail/9NT7MMML1G58). Microsoft signs the Store build and keeps it up to date.
- **Any download:** check it against the SHA-256 checksums published with each release, or build it from source.

Signed downloads on every platform are the plan. [Supporting the project](#support) helps pay for the certificates.

## Support

This project is free and open source. If it saves you time, you can support [Team 21](https://t21.dev) on [Patreon](https://www.patreon.com/triptex). It pays for code signing, app store fees and servers. In Bangladesh? You can support in taka on [SupportKori](https://www.supportkori.com/triptex).

## Licence

[GPL-3.0-or-later](LICENSE). rKey is free software: you can change it and share it under the terms of the GNU General Public License, version 3 or later.

## Privacy and terms

rKey collects no personal data and makes no network requests of its own. Read the [privacy policy](PRIVACY.md) and the [terms of use](TERMS.md).
