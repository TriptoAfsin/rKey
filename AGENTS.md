# rKey: agent instructions

rKey is a global hotkey manager for Windows, written in Rust. It replaces WinHotKey 0.70: it does everything WinHotKey does, adds more, and uses less memory. The settings window is built with GPUI, the GPU UI framework the Zed editor is built on.

Read this file before you change anything. Read [DESIGN.md](DESIGN.md) before you touch the UI.

## The one rule that shapes everything

**The program that stays running must stay tiny.** WinHotKey uses about 1.4 MB of working set and 2.8 MB of private bytes. rKey must stay below that while idle, and README states the measured numbers. GPUI alone costs about 88 MB (the Direct3D device, the driver and DirectWrite; measured in Kitab), so GPUI may never be loaded by the program that stays running.

So rKey is two executables:

| Program | What it is | Runs | Links |
|---|---|---|---|
| `rkey.exe` | The hotkey daemon, the tray icon and the command line | Always, from sign-in | `windows-sys` and `rkey-core` only. **No GPUI, no tokio, no async, no allocator crates.** |
| `rkey-settings.exe` | The settings window (GPUI) | Only while the window is open | GPUI, gpui-component (if used), `rkey-core` |

The settings window writes the config file, tells `rkey.exe` to reload, and exits when it is closed. Closing it must free its memory completely. It never "hides to tray".

## Workspace layout

```
crates/
  rkey-core/       Config model (serde + TOML), hotkey parsing and formatting,
                   conflict checks, the WinHotKey importer. Pure Rust, no Win32
                   calls, unit-tested on any OS.
  rkey/            rkey.exe: daemon + tray + CLI. windows-sys only.
  rkey-settings/   rkey-settings.exe: the GPUI settings window.
assets/icon/       rkey.svg (app), rkey-tray.svg (tray). The only icon sources.
packaging/windows/ Inno Setup script, app manifest, .ico files made from the SVGs.
tools/             bench.ps1 (memory and CPU numbers), make_icons.py (the .ico files).
docs/perf/         Benchmark results, <tag>-<arch>.json per release (CI writes them).
```

## How the pieces talk

- **Config:** `%APPDATA%\rKey\config.toml`. Portable mode: a `config.toml` next to `rkey.exe` wins. Writes are atomic (write `config.toml.tmp`, then `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`), and the previous file is kept as `config.toml.bak`.
- **Reload:** `rkey-settings.exe` sends `WM_COPYDATA` with `"reload"` to the daemon's message-only window (class `rKey.Daemon`). The daemon re-reads the file, unregisters every hotkey, registers the new set and replies with a result per hotkey (registered, or taken by another program). The settings window shows those results.
- **Single instance:** named mutex `Local\rKey.Daemon`. Starting `rkey.exe` a second time just tells the running one to reload.
- **Settings from the tray:** the daemon starts `rkey-settings.exe`. If one is already open, it brings that window to the front instead.

## Starting with Windows

The hotkeys always run in the user's session, in `rkey.exe`: Windows only delivers hotkeys, typing and window control to programs on the user's desktop, and services run in session 0, which has none. So there are four ways to start, and only one is ever set up (`win/startup.rs`):

1. **When I sign in** (default, no admin needed): a value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
2. **When I sign in, with admin rights:** a Task Scheduler task `\rKey\rKey` with a logon trigger, *Run with highest privileges*, no time limit, restart on failure (3 tries, 1 minute apart), and not stopped on battery. Windows blocks a normal program from typing into or moving an elevated window (UIPI); running elevated fixes that with no UAC prompt at each sign-in.
3. **As a Windows service:** the `rKey` service (`win/service.rs`, LocalSystem, automatic start, restarts itself on failure) is a supervisor. When someone signs in it starts `rkey.exe` in their session with `WTSQueryUserToken` + `CreateProcessAsUserW`, and every 30 seconds it starts it again if it has stopped.
4. **As a Windows service, with admin rights:** the same, starting `rkey.exe` with the user's linked admin token.

The service starts `rkey.exe --supervised` and waits on its process handle, so it starts it again within a second whenever it exits; the tray then offers *Restart rKey* instead of *Exit*. It logs to `C:\ProgramData\rKey\service.log`.

Changing between them needs admin rights whenever a task or the service is involved; `startup::set` does all of it in one elevated `rkey.exe startup apply <mode>`, so Windows asks at most once. CLI: `rkey startup enable [--elevated] [--service]`, `rkey startup disable`, `rkey startup status --json`. Windows starts the service as `rkey.exe service run [--elevated]`.

## End-to-end tests

`crates/rkey-e2e` drives the real `rkey.exe` and `rkey-settings.exe` in an isolated instance: `RKEY_INSTANCE=<name>` (rkey_core::instance) gives them their own daemon window class, single-instance locks, data folder (portable, in %TEMP%) and WinHotKey test key, so tests run beside a real rKey without touching it. Test hotkeys are Ctrl+Alt+Shift+F13 and up.

```powershell
cargo build -p rkey -p rkey-settings -p rkey-e2e --features rkey-settings/e2e
target\debug\rkey-e2e.exe --bin-dir target\debug                 # A, C, D, E
target\debug\rkey-e2e.exe --bin-dir target\debug --real-input    # also B and D6: presses keys, moves the pointer
```

Flows: **A** daemon (start, single instance, reload on edit, broken config, pause/resume, taken shortcuts, quit) · **B** real key presses (hidden command, typed text, window snapping) · **C** command line (version, check, list, WinHotKey import, export, exit codes) · **D** the window through its automation channel (create, clash, toggle, remove/undo, view and theme, title-bar drag, position restore) · **E** the MSIX builds. The automation channel (`rkey-settings/src/automation.rs`, a localhost line-JSON socket) exists only with the `e2e` feature; CI checks the release build doesn't contain it. Every new feature gets a flow.

## Microsoft Store (MSIX)

`tools/package_msix.py <version> <arch> <folder>` builds `dist/rKey_<version>_<arch>.msix` from `packaging/windows/msix/AppxManifest.xml` (release.yml runs it and keeps the result as the `rkey-msstore-<arch>` artifact; the Store signs it, so it isn't a release download). Partner Center steps live outside the repo, in `M:\Random Projects\rKey - Microsoft Store Listing`.

In the package (`win::packaged()`):
- rkey-settings.exe is the app in Start; the manifest's `windows.startupTask` starts rkey.exe at sign-in, and Windows manages it (Settings > Apps > Startup). `startup::status()` says `store` and `set()` refuses.
- The Windows service and the admin-rights task are not offered: a packaged service needs the restricted `packagedServices`/`localSystemServices` capabilities, and the task would point at a versioned path that each update replaces.
- %APPDATA% writes are redirected into the package's LocalCache; "Open folder" opens that real folder.
- `rkey` in terminals is the app execution alias for rkey.exe.

## Memory rules for `rkey.exe`

- `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, static CRT (`-C target-feature=+crt-static`).
- No heavy dependencies. Before adding any crate to `rkey` or `rkey-core`, check `cargo bloat` and the bench, and say what it costs in the PR.
- After hotkeys are registered and the tray icon is up, call `SetProcessWorkingSetSize(-1, -1)` (or `EmptyWorkingSet`). Do it again after each reload.
- Nothing polls. The daemon sleeps in `GetMessageW`. Idle CPU must read 0.0 %.
- App-specific hotkeys (fire only in one app) use `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` to register and unregister those hotkeys as focus changes. **Never a low-level keyboard hook** (`WH_KEYBOARD_LL`): it runs on every key press system-wide and antivirus programs flag it.
- Icons for the tray are loaded once and kept. The settings window, not the daemon, extracts app icons for the list.

## Feature parity checklist (WinHotKey 0.70)

Every item must work before 1.0. These come from WinHotKey's own strings and its registry format.

- Modifiers Alt, Ctrl, Shift, Windows, plus a key. Warns when no modifier is chosen ("This is very dangerous") and when the Windows key is left out (may clash with other apps).
- Description (optional).
- **Launch an application:** parameters, start-in folder, show as Normal, Minimized or Maximized.
- **Open a document.**
- **Open a folder.**
- **Type some text:** typed as keystrokes or pasted (WinHotKey's "TypeText method").
- **Control the current window:** Maximize to the screen, Minimize to the taskbar, Restore to its original size, Toggle maximize and original size.
- Built-in Windows keys shown read-only in the list (Win+E, Win+R, Win+L…), with "Show built-in Windows keys" to hide them.
- Run on Windows startup.
- Tray icon; double-click opens the settings.
- **Import:** `HKCU\Software\Brian Mathis\WinHotKey\Default\<code>`. The subkey name is the shortcut: Delphi `ShortCut` bits (Shift `0x2000`, Ctrl `0x4000`, Alt `0x8000`) plus `0x10000` for Windows, plus the virtual-key code. Example: `16453` = `0x4045` = Ctrl+E; `82042` = `0x1407A` = Win+Ctrl+F11. Values: `type` (0 app, then document, folder, text, window), `target`, `params`, `start`, `showMode`, `description`.

## Beyond WinHotKey

- Key recorder: press the shortcut instead of ticking boxes.
- Conflict check before saving: against the user's own hotkeys, Windows' built-in keys, and a live `RegisterHotKey` test that shows when another program holds the shortcut.
- Enable/disable a hotkey without deleting it.
- Hotkeys that only work in one app (by exe name).
- More actions: open a URL, run a command hidden, focus the app if it's already running and launch it if not, volume and media keys.
- Window positions: halves, quarters, center, maximize, next monitor, keep on top, close, and a **custom position captured from a real window** (x, y, width, height per monitor, rescaled for DPI). Launch hotkeys can also place the new window.
- Text snippets with `{date}`, `{time}`, `{clipboard}`.
- Search and groups in the list.
- Light and dark mode, following Windows by default.
- `rkey list --json`, `rkey run <id>`, `rkey import winhotkey`, `rkey export`, so scripts and agents can use it.

## Build and check

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p rkey -p rkey-settings
pwsh tools/bench.ps1                       # memory and CPU of the release build
pwsh tools/bench.ps1 -Compare WinHotKey   # side by side, if WinHotKey is running
```

GPUI: follow Kitab's lead (`L:\codebase\Work\t21\kitab`). Pin `gpui = "0.2.2"` from crates.io and, if Windows patches are needed, copy them via a `tools/patch_gpui.py` into a git-ignored `vendor/` folder with `[patch.crates-io]`. Kitab's "Lean" (no 4x MSAA path texture, 2 swap-chain buffers), "Fonts" (no font update check at start-up) and "Frames" (no redraw when nothing changed) patches all apply here.

## Rules

1. Windows only. `#![cfg(windows)]` where needed, but `rkey-core` stays portable so its tests run anywhere.
2. No `unsafe` outside the Win32 modules in `crates/rkey/src/win/`. Each `unsafe` block gets a `// SAFETY:` comment.
3. Every user-facing string follows DESIGN.md's copy rules: short, plain, sentence case.
4. Never invent performance numbers. README and release notes only show numbers produced by `tools/bench.ps1`, with the date and the machine.
5. A change to the config format needs a version bump in the file (`version = 1`) and a migration in `rkey-core`.
6. Don't commit build output, `vendor/`, or `*.ico` made by hand. Icons are generated from `assets/icon/*.svg`.
7. Commit messages: Conventional Commits (`feat:`, `fix:`, `perf:`, `docs:`, `ci:`). `CHANGELOG.md` gets an entry under *Unreleased* in the same change.

## Cleaning up build output

`target/` grows to many GB. Run `cargo clean` only when the task is finished and the tests passed, never midway, and never when the user still needs an installer from `target/` or `dist/`. Stop running `rkey.exe` / `rkey-settings.exe` first (Windows locks files in use).
