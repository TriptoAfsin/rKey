# rKey design

How rKey looks and behaves. New UI must follow this file. If the code and this file disagree, fix one of them on purpose, in the same change.

Source of truth in code (once it exists): `crates/rkey-settings/src/theme.rs` (tokens for both modes). The clickable reference is the **rKey prototype** ([`docs/design/prototype.html`](docs/design/prototype.html), also published as a private claude.ai artifact); the app icon is `assets/icon/rkey.svg`.

## Principles

- **The shortcut is the hero.** Every row leads with the keys themselves, drawn as keycaps. What it does comes second, the path third.
- **Native, not web.** Segoe UI Variable, Windows' own accent colour, Mica-like quiet surfaces, real keyboard navigation. It should feel like it shipped with Windows 11, only faster.
- **WinHotKey's shape, made modern.** People switching from WinHotKey should know where everything is: a toolbar, one list (Hotkey, Name, Action, Target), and a dialog that asks the same questions in the same order. What changes is the finish, the warnings and the speed, not the layout.
- **One dialog deep.** WinHotKey stacks New Hotkey, then Advanced, then a file picker. rKey's Advanced options fold open inside the one dialog; only the system file picker ever sits on top of it.
- **Quiet chrome.** One labelled button (New hotkey). Everything else in the toolbar is an icon with a tooltip, and warnings in the list are an icon whose tooltip explains, never a sentence squeezed under a name.
- **Warn before, not after.** Conflicts, missing files and risky shortcuts are shown while you edit, before Save.
- **Light by being lean.** Nothing animates unless it explains a change. Idle CPU in the settings window is 0 %. The window draws only when something changed.
- **Plain copy.** Short sentences in sentence case. Name things the way people say them ("Open a folder", not "Folder action"). Helper text explains what will happen.

## Modes

Light and dark are both first-class. The default is **System** (follows Windows' "Choose your app mode" and switches live when it changes, via `WM_SETTINGCHANGE` / `ImmersiveColorSet`). Settings › Appearance offers System, Light, Dark. The tray icon follows the *taskbar* mode, which can differ from the app mode.

## Colour tokens

Components never contain a literal colour.

| Token | Light | Dark | Use |
|---|---|---|---|
| `bg` | `#FBFBFD` | `#121317` | Window and list |
| `panel` | `#F3F4F8` | `#0E0F12` | Sidebar, title bar, status bar |
| `raised` | `#FFFFFF` | `#1C1E24` | Editor panel, menus, inputs, cards |
| `hover` | `#EEF0F5` | `#1A1C21` | Row hover |
| `btn-hover` | `text` at 7 % | `text` at 10 % | Ghost and outline button hover, menu item hover (reads on `panel`, `bg` and `raised` alike) |
| `btn-press` | `text` at 14 % | `text` at 18 % | Button pressed |
| `selected` | accent at 10 % on `bg` | accent at 16 % on `bg` | Selected row |
| `line` | `#E3E5EC` | `#26282F` | Every hairline |
| `text` | `#15171C` | `#ECEDF1` | Primary text |
| `muted` | `#555B69` | `#A3A7B3` | Secondary text, idle icons |
| `faint` | `#6B7180` | `#8D919D` | Paths, counts, helper text |
| `accent` | Windows accent, else `#2F5BEA` | Windows accent (light variant), else `#7C9BFF` | Focus ring, primary button, toggles, selection |
| `on-accent` | `#FFFFFF` | `#0B1230` | Text on the primary button |
| `keycap` | `#FFFFFF` | `#24272F` | Keycap face |
| `keycap-edge` | `#C9CED9` | `#0A0B0E` | Keycap bottom edge (2 px) |
| `keycap-line` | `#D9DDE6` | `#363A44` | Keycap outline |
| `spark` | `#E59400` | `#FFB020` | "Just fired" flash on a row, the icon's spark. Never text |
| `ok` | `#1F9D63` | `#4CC38A` | Registered, file found |
| `warn` | `#A86A0B` | `#E6B450` | Conflicts with another hotkey, no Windows key |
| `bad` | `#C9302C` | `#F06A6A` | Taken by another program, missing file, delete |

**Accent:** read from `UISettings::GetColorValue(Accent)` (light mode uses `AccentDark1`, dark mode `AccentLight2`). Keep the hue; move the OKLCH lightness until it reaches 3:1 against `bg` as a mark and 4.5:1 where it is text. Settings › Appearance can turn off "Use Windows accent colour", which falls back to the cobalt from the icon.

**Contrast:** `text` ≥ 7:1 on `bg`; `muted` and `faint` ≥ 4.5:1 on `bg`, `panel` and `raised`.

## Depth

| Token | Light | Dark |
|---|---|---|
| `elev` (raised button, keycap) | `0 0 0 1px keycap-line, 0 2px 0 keycap-edge` | same tokens |
| `float` (menus, editor panel edge) | `0 0 0 1px rgba(20,22,40,.06), 0 8px 24px rgba(20,22,40,.10)` | `0 0 0 1px rgba(0,0,0,.6), 0 12px 32px rgba(0,0,0,.45)` |

No blur, no gradients. The editor panel is separated by a hairline and `float` on its left edge only.

## Type

| Role | Face | Size / weight |
|---|---|---|
| UI text | Segoe UI Variable Text | 13 px / 400; labels 12 px / 600 |
| Titles | Segoe UI Variable Display | 18 px / 600 (panel title), 13 px / 600 (section) |
| Keycaps | Segoe UI Variable Text | 12 px / 600, tabular figures |
| Paths, arguments, snippets | Cascadia Mono | 12 px / 400 |

System fonts only, so nothing is embedded in the binary. Sentence case everywhere; the only uppercase is the 11 px sidebar section labels, with 0.04 em letter-spacing.

## Spacing and shape

4 px grid. Row height 44 px (comfortable) or 32 px (compact, Settings › Appearance). Radii: 6 px controls, 8 px panels and menus, 5 px keycaps. Hairlines are 1 px at any DPI scale.

## Window

Default 960 × 600, minimum 640 × 420, remembers size and position per monitor. Client-drawn title bar with Windows' own caption buttons (snap layouts must work on hover over Maximize).

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ [icon] rKey                                              (● Running)  ─ □ ✕ │ title bar
│ [+ New hotkey]  ✎  🗑                          [🔍 Search     ] [≡|⌨]  ⚙   │ toolbar
├──────────────────────────────────────────────────────────────────────────────┤
│ Hotkey             Name                 Action                  Target    On │
│ ▭ [Ctrl][E]        Everything           Launch app…             C:\Pro…   ◉ │
│ ▭ [⊞][Alt][T]      Windows Terminal     Launch app…             C:\Use…   ◉ │
│ ▭ [⊞][Alt][←]      Left half            Control win…            Current…  ◉ │
│ ▭ [⊞][F]           Search in VS Code ⚠  Run command             code …    ◉ │
│ › Built into Windows (31)                                                    │
├──────────────────────────────────────────────────────────────────────────────┤
│ rkey.exe 1.0 MB, 0 % CPU   11 of 12 hotkeys on   Starts at sign-in…         │ status bar
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Title bar** (40 px, `panel`): icon, "rKey", then on the right a Running / Paused pill (click pauses every hotkey) and the caption buttons. Nothing else. The caption buttons are drawn like Windows 11's own: 46 px wide, the full bar height, Segoe Fluent Icons glyphs (Segoe MDL2 Assets on Windows 10) at 10 px, `btn-hover` / `btn-press`, and Close turns `caption-close` red (`#C42B1C`, white glyph). They are Windows control areas, so snap layouts work.
- **Toolbar** (46 px, `panel`, hairline below; every control in it is 32 px tall, and icon groups are 26 px buttons inside a 32 px frame): left, the primary **New hotkey** button and two icon buttons, Edit (Enter) and Remove (Delete), disabled until a row is selected. Right, search (220 px, Ctrl+F), the List / Keyboard view switch as two icons, and Settings as an icon. Every icon button has a tooltip naming it and its key.
- **List:** a table, not cards. Columns Hotkey (action icon + keycaps), Name, Action, Target (paths in Cascadia Mono, ellipsised, the full text in a tooltip), On (switch), and a ⋯ menu button shown on the hovered or selected row. Hotkey, Name and Action are resizable: drag the hairline at a header's right edge (col-resize cursor, `line` turning `accent` on hover and while dragging), double-click it for the default width (210, 240, 150 px; at least 120, 90, 80). Target takes the rest and never drops below 120 px; on a narrow window the others give way first. Widths are kept in `columns.json` next to `window.json`. Single selection; double-click or Enter edits; Space toggles; Delete removes with an Undo toast; ↑/↓ move the selection. Right-click a row (or its ⋯) for a menu: Edit, Turn on/off, then Remove in `bad`, each with its key; right-click empty space offers New hotkey. Scrollbars are always shown.
- **Built into Windows:** a collapsed group row at the bottom ("Built into Windows (31)"), WinHotKey's built-in rows. Expanded, they're read-only, with the Windows logo in the same icon box as your rows' action icons, greyed keycaps, and a lock in the On column whose tooltip says a hotkey of your own takes it over. Search always includes them. Settings can hide the group.
- **States on a row:** clash = a `warn` triangle right after the name; hovering or focusing it shows a tooltip card ("Shortcut clash" in `warn`, then the reason). Taken by another program or missing file = the same pattern in `bad`. Disabled = row text in `faint`, keycaps outlined only.
- **"Just fired":** when a hotkey fires while the window is open, its keycaps flash `spark` for 600 ms. Off when animations are off.
- **Status bar** (28 px, `panel`): the daemon's own numbers (private memory and CPU, read with `GetProcessMemoryInfo` once a second while the window is open), how many hotkeys are on, and how rKey starts. Clicking the last opens Settings.

## Keyboard view

An optional second view (the keyboard icon), never the default. A row of modifier chips ("Holding: Win, Win + Alt, Win + Shift, Win + Ctrl, Ctrl, Ctrl + Alt, Ctrl + Shift", each with its count) above a drawn keyboard. On the chosen layer each key is one of: **yours** (`accent` fill, the hotkey's name under the legend), **Windows uses it** (`res` fill, the Windows function under the legend), or **free** (plain keycap). Held modifiers are drawn pressed. Clicking yours opens its edit dialog; clicking free or Windows' opens New hotkey with that shortcut filled in. A legend under the keyboard says what each colour means.

## Edit dialog

Modal, 460 px, centred on the window over a `scrim`. Opens for New hotkey (Ctrl+N), Edit (Enter / double-click), or a key in the keyboard view. The fields follow WinHotKey's own order:

1. **Description** (optional): placeholder is the target's own name.
2. **When I press these keys:** a recorder well. Focus it and press the keys; they appear as keycaps live. Win is captured with a `RegisterHotKey` probe while recording, never a keyboard hook. Below it, WinHotKey's way: tickboxes Alt, Ctrl, Shift, Windows, then "along with" a key dropdown.
   - Verdict line under them, updated as you type: `ok` "Free", `warn` "Already used by *Find files*", `warn` "Windows uses this for *Feedback Hub*. rKey will take it over.", `warn` "No Windows key: other apps may use this too", `bad` "Taken by another program", `bad` "No modifier: this key would fire while you type".
3. **I want rKey to:** a dropdown, WinHotKey's actions first: Launch an application, Open a document, Open a folder, Type some text, Control the current window; then rKey's: Open a web page, Run a command, Change volume or media, Show or hide the desktop.
4. **Fields for that action:** path with Browse… and a live `ok` "Found" / `bad` "File not found"; Type text has a box with `{date}` `{time}` `{clipboard}` chips and "Type it key by key / Paste it".
   - **Control the current window** is a grid of position tiles, four across, each a small drawing of a screen with the window's spot filled in, and a short label: Maximize, Left half, Right half, Top half, Bottom half, Top left, Top right, Bottom left, Bottom right, Center, Next monitor, Toggle maximize, Restore, Minimize, Keep on top, Close, Custom. WinHotKey's four (maximize, minimize, restore, toggle) are all there. The tiles are a radio group (arrow keys move, Space picks).
   - **Custom** opens a capture box: **Capture from a window**, then click any window; rKey records its position and size (in pixels, on that monitor) and shows them with the drawing. "Capture again" replaces them. The daemon applies it with `SetWindowPos`, scaled if the monitor's DPI changed.
5. **Advanced** (folded): parameters, start in this folder, display the window (normal, minimized, maximized), **place the window** (Where it opens, Left half, Right half, Center, Maximize, Custom, as six tiles; Custom uses the same capture box), if it's already open (switch to it / run it again, with a line saying what each does), run as administrator, only in this app.
6. **Footer:** Remove (ghost `bad`, confirms inside the dialog), Try it (runs the action now), Cancel, Save (primary). Ctrl+S saves, Esc cancels.

## Settings

The gear opens a 560 px dialog of the same kind. Sections: **Startup** (start rKey when I sign in; work in admin windows too, with one line on why), **Appearance** (System / Light / Dark; show Windows' own shortcuts in the list), **WinHotKey** (import, with the count found and each shortcut listed, or a done note telling you to turn off WinHotKey's own startup), **Config file** (the path, Export…, Import…). Done closes it.

## Keyboard shortcuts

Ctrl+F search, Ctrl+N new, Enter edit, Space toggle on/off, Delete remove (with undo toast), ↑/↓ move the selection, Ctrl+S save, Esc close a dialog, Ctrl+, settings, F5 reload from disk. Every control is reachable with Tab and shows a 2 px `accent` focus ring.

## Tray menu

Native `TrackPopupMenu` (dark when the taskbar is dark, via `SetPreferredAppMode`). Items: Open rKey, Pause all hotkeys (checked state), Reload, Start at sign-in (checked), Exit. Double-click opens the settings window. The tray icon dims while paused.
