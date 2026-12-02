# Changelog

All notable changes to rKey. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.7] - 2026-12-02

### Added

- Right-click a hotkey, or press the ⋯ button on its row, for Edit, Turn on/off and Remove. Right-click empty space for New hotkey.
- Hover a cut-off path in the Target column to see all of it.
- Scrollbars are always shown in the list, the keyboard view and the dialogs.
- Resize the Hotkey, Name and Action columns by dragging the line at a header's edge; double-click it to reset. The widths are remembered.

### Changed

- Buttons show a clear hover and pressed state everywhere, including the dialog's close button and menu items.
- Edit and Remove in the toolbar sit in one framed group, like the view switch, and every toolbar control is the same height.
- Minimize, maximize and close are the size of Windows' own caption buttons, with Windows' red hover on close.
- The shortcut verdict icon in the edit dialog lines up with its text.
- Built-in Windows rows use the same icon box as your own hotkeys, and their lock explains itself.

- *If it's already open* says *Run it again* instead of *Open another*, with a line under it explaining each choice. Apps that only run once (Everything, for example) reuse their open window when started again and put the cursor where they choose, as they did under WinHotKey; *Switch to it* brings the window back exactly as you left it.

## [0.1.6] - 2026-11-28

### Added

- A CI job that installs rKey, updates an old per-user install in every startup mode, and uninstalls (`tools/test_installer.ps1`).
- Terms of use (`TERMS.md`), linked from the README and Settings > About.

### Changed

- The installer puts rKey in `Program Files\rKey` and asks for admin rights once. Updating from an earlier, per-user install (`%LOCALAPPDATA%\Programs\rKey`) moves it: rKey starts the same way as before (at sign-in, with admin rights, or as a service) and your hotkeys stay in `%APPDATA%\rKey`. The old files, Start menu shortcut and Apps entry are removed.
- An update keeps how rKey starts; only a first install offers *Start rKey when I sign in*.
- The privacy policy covers everything the Microsoft Store asks about: each file rKey keeps, what it reads and when, permissions, the Store and GitHub, children, deleting your data, changes and contact.

## [0.1.5] - 2026-11-27

### Added

- Settings > About has a **Docs** link to the README on GitHub.

### Changed

- The README covers updating, the installer's Open rKey, the service's Restart rKey and log, the close notice, and the new appearance settings.

## [0.1.4] - 2026-11-27

### Fixed

- Installing an update while rKey runs no longer fails with a file in use. With *As a Windows service*, the service runs from rkey.exe itself, so setup moves the running file aside, installs the new one, and restarts the service (Windows asks for admin rights once) so it runs the new code. Before this, an update left the old service running, and it didn't bring rKey back after Exit.
- `rkey service restart` (admin) restarts the rKey service.

## [0.1.3] - 2026-11-27

### Changed

- The installer's last page offers **Open rKey**, which opens the window. The hotkeys start either way.

### Fixed

- Updating while rKey runs as a Windows service: setup stops rKey first and the service waits until setup is done, so no file is left in use.

## [0.1.2] - 2026-11-27

### Added

- Microsoft Store package (MSIX): a startup task Windows manages, the `rkey` command in terminals, and tiles in every size. Built by the release workflow as an artifact for Partner Center.
- Motion: dialogs ease in, toasts slide up, the list and keyboard views cross-fade, all off when Settings > Animations or Windows' Animation effects is off.
- End-to-end tests (`crates/rkey-e2e`) for the daemon, the command line, the window and the Store package, in an isolated instance beside a real rKey.
- Every dialog animates out as well as in.
- Removing a hotkey asks first, in a small dialog (toolbar, Delete key and the editor's Remove).
- Settings > Appearance: accent colour (Windows' own or seven presets), interface size (90 to 125 %) and text size.
- Settings > About: version, where this copy came from, and links to the project, release notes, issues, privacy policy and licence.
- Closing the window shows a notification that rKey is still running in the tray (can be turned off in Settings).

### Changed

- Options (typing method, window display, if already open, media, mode, keyboard layers) show which one is chosen clearly.
- The Description box shows the hotkey's own name as its placeholder.
- Bigger buttons, inputs and switches throughout.
- Started by the rKey service, the tray menu offers *Restart rKey* instead of *Exit*, and says the service started it.

### Fixed

- The window's position is saved as soon as a move or resize settles, so it survives however the window ends.
- With *As a Windows service*, the service now watches rkey.exe and starts it again within a second if it exits for any reason, so hotkeys keep working. It logs what it does to `C:\ProgramData\rKey\service.log`.
- A config file with a mistake no longer spills its error over the status bar: the first line shows, the rest on hover.

## [0.1.1] - 2026-11-27

### Added

- Start rKey as a Windows service: the rKey service starts rKey for whoever signs in and restarts it if it stops, optionally with admin rights. Settings has a single *Starts with Windows* choice for all four ways; `rkey startup enable --service [--elevated]` does the same.

### Fixed

- The rKey window can be dragged by its title bar again (and snapped, and moved to another monitor). A focus-tracking area around the title bar made gpui swallow the press.
- The warning sign under the shortcut lines up with its text.

## [0.1.0] - 2026-11-27

The first release: hotkeys, the tray icon, the settings window and the command line.

### Added

- The settings window (`rkey-settings.exe`, GPUI with gpui-component): WinHotKey's toolbar, list and edit dialog made modern, a key recorder, clash warnings (including shortcuts another program holds), window positions with a picker and window capture, an optional keyboard view, settings for start-up, theme and WinHotKey import, light and dark mode with the Windows accent colour, and a window that remembers where it was on any monitor. Dialogs never cover the title bar, so the window can always be dragged.
- `rkey import winhotkey --dry-run`.
- Windows' Game Bar and taskbar jump-list shortcuts in the built-in list.
- Project set up: AGENTS.md, DESIGN.md, app and tray icons, the build and release workflows, and `tools/bench.ps1` for the memory and CPU numbers.
- Settings window design: WinHotKey's layout made modern (toolbar, list, edit dialog), clash warnings as tooltips, a window position picker with window capture, and an optional keyboard view. See DESIGN.md and docs/design/prototype.html.
