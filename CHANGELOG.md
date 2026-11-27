# Changelog

All notable changes to rKey. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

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
