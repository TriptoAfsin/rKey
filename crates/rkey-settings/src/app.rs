// SPDX-License-Identifier: GPL-3.0-or-later
//! The window (DESIGN.md, "Window"): title bar, toolbar, the hotkey list or
//! the keyboard view, the status bar, and the edit and settings dialogs.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use gpui::AppContext;
use gpui::prelude::FluentBuilder;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Corner, Div, DragMoveEvent,
    Entity, FocusHandle, Focusable, FontWeight, Hsla, InteractiveElement, IntoElement, KeyBinding,
    Keystroke, MouseButton, MouseDownEvent, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, WindowControlArea,
    actions, div, img, px, relative, svg,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::kbd::Kbd;
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_component::scroll::ScrollbarAxis;
use gpui_component::switch::Switch;
use gpui_component::tooltip::Tooltip;
use gpui_component::{Disableable, Icon, IconName, Selectable, Sizable, StyledExt, h_flex, v_flex};
use rkey_core::builtin::builtins;
use rkey_core::config::{Config, Hotkey, TextSize, ThemeMode};
use rkey_core::conflict::{self, Level, Verdict};
use rkey_core::keys::{Chord, Mods, key_from_name};
use rkey_core::paths::{self, CONFIG_FILE, STATUS_FILE};
use rkey_core::status::{DaemonStatus, RegState};

use crate::editor::Editor;
use crate::theme::{self, Palette};
use crate::theme::{sz, ts};
use crate::win;

actions!(
    rkey,
    [
        NewHotkey,
        EditSelected,
        RemoveSelected,
        ToggleSelected,
        FocusSearch,
        SelectNext,
        SelectPrev,
        OpenSettings,
        ReloadConfig,
        CloseOverlay,
        SaveEditor
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewHotkey, Some("RKey")),
        KeyBinding::new("ctrl-f", FocusSearch, Some("RKey")),
        KeyBinding::new("ctrl-,", OpenSettings, Some("RKey")),
        KeyBinding::new("f5", ReloadConfig, Some("RKey")),
        KeyBinding::new("enter", EditSelected, Some("HotkeyList")),
        KeyBinding::new("delete", RemoveSelected, Some("HotkeyList")),
        KeyBinding::new("space", ToggleSelected, Some("HotkeyList")),
        KeyBinding::new("down", SelectNext, Some("HotkeyList")),
        KeyBinding::new("up", SelectPrev, Some("HotkeyList")),
        KeyBinding::new("escape", CloseOverlay, Some("RKeyOverlay")),
        KeyBinding::new("ctrl-s", SaveEditor, Some("RKeyOverlay")),
    ]);
}

/// An icon from rKey's own set (assets.rs).
pub fn own_icon(name: &str) -> Icon {
    Icon::new(IconName::Plus).path(SharedString::from(format!("icons/rkey-{name}.svg")))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    List,
    Keyboard,
}

struct Toast {
    text: SharedString,
    undo: Option<(usize, Hotkey)>,
    seq: u64,
}

pub struct SettingsApp {
    pub dir: PathBuf,
    pub cfg: Config,
    pub load_error: Option<String>,
    status: Option<DaemonStatus>,
    status_stamp: Option<SystemTime>,
    running: bool,
    mem_kb: Option<u64>,
    cpu_pct: f32,
    last_cpu: Option<(u64, Instant)>,
    view: ViewMode,
    layer: Mods,
    search: Entity<InputState>,
    query: String,
    pub selected: Option<String>,
    builtin_open: bool,
    pub editor: Option<Editor>,
    settings_open: bool,
    startup: Option<String>,
    startup_busy: bool,
    winhotkey_found: Option<usize>,
    toast: Option<Toast>,
    toast_seq: u64,
    /// Bumped whenever a dialog opens, so its entrance plays each time.
    overlay_seq: u64,
    /// Bumped on every move or resize; the position is saved once it settles.
    bounds_seq: u64,
    /// Widths of the Hotkey, Name and Action columns (unscaled px).
    cols: [f32; 3],
    cols_seq: u64,
    /// The column edge being dragged, set when the pointer goes down on it.
    col_resize: Option<ColResize>,
    /// A dialog is playing its closing animation.
    closing: bool,
    /// The remove confirmation is open for this hotkey.
    confirm_remove: Option<usize>,
    focus: FocusHandle,
    list_focus: FocusHandle,
    pub overlay_focus: FocusHandle,
    _subs: Vec<Subscription>,
}

fn read_config(dir: &std::path::Path) -> (Config, Option<String>) {
    match std::fs::read_to_string(dir.join(CONFIG_FILE)) {
        Ok(t) => match Config::from_toml(&t) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e.to_string())),
        },
        Err(_) => (Config::default(), None),
    }
}

impl SettingsApp {
    pub fn new(dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (cfg, load_error) = read_config(&dir);
        theme::apply(&cfg.settings, window, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let mut subs = vec![
            cx.subscribe(&search, |this: &mut Self, s, e: &InputEvent, cx| {
                if let InputEvent::Change = e {
                    this.query = s.read(cx).value().to_string();
                    if this.view != ViewMode::List {
                        this.view = ViewMode::List;
                    }
                    cx.notify();
                }
            }),
        ];
        subs.push(
            cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
                if this.cfg.settings.theme == ThemeMode::System {
                    theme::apply(&this.cfg.settings, window, cx);
                }
            }),
        );
        // Remember where the window is, once a move or resize settles, so the
        // position survives however the window ends (bounds.rs).
        subs.push(
            cx.observe_window_bounds(window, |this: &mut Self, window, cx| {
                this.bounds_seq += 1;
                let seq = this.bounds_seq;
                let wb = window.window_bounds();
                let dir = this.dir.clone();
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(400))
                        .await;
                    let still = this
                        .update(cx, |this, _| this.bounds_seq == seq)
                        .unwrap_or(false);
                    if still {
                        crate::bounds::save(&dir, wb);
                    }
                })
                .detach();
            }),
        );
        let cols = crate::bounds::load_columns(&dir);
        let selected = cfg.hotkeys.first().map(|h| h.id.clone());
        let mut me = SettingsApp {
            dir,
            cfg,
            load_error,
            status: None,
            status_stamp: None,
            running: false,
            mem_kb: None,
            cpu_pct: 0.0,
            last_cpu: None,
            view: ViewMode::List,
            layer: Mods::WIN | Mods::ALT,
            search,
            query: String::new(),
            selected,
            builtin_open: false,
            cols,
            cols_seq: 0,
            col_resize: None,
            editor: None,
            settings_open: false,
            startup: None,
            startup_busy: false,
            winhotkey_found: None,
            toast: None,
            toast_seq: 0,
            overlay_seq: 0,
            bounds_seq: 0,
            closing: false,
            confirm_remove: None,
            focus: cx.focus_handle(),
            list_focus: cx.focus_handle(),
            overlay_focus: cx.focus_handle(),
            _subs: subs,
        };
        me.poll(cx);
        me.start_polling(cx);
        me.refresh_startup(cx);
        me.refresh_winhotkey(cx);
        window.focus(&me.list_focus);
        #[cfg(feature = "e2e")]
        crate::automation::start(&me.dir, window, cx);
        me
    }

    // ---------- background ----------

    /// Once a second while the window is open: is the daemon running, what
    /// did it register, and its memory and CPU for the status bar.
    fn start_polling(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let running = win::daemon_running();
        if running != self.running {
            self.running = running;
            changed = true;
        }
        let path = self.dir.join(STATUS_FILE);
        let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if stamp != self.status_stamp {
            self.status_stamp = stamp;
            self.status = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| DaemonStatus::from_json(&t));
            changed = true;
        }
        if let (true, Some(pid)) = (running, self.status.as_ref().map(|s| s.pid)) {
            if let Some(u) = win::usage(pid) {
                let now = Instant::now();
                if let Some((cpu, at)) = self.last_cpu {
                    let wall = now.duration_since(at).as_nanos() as f64 / 100.0;
                    if wall > 0.0 {
                        let pct = ((u.cpu_100ns.saturating_sub(cpu)) as f64 / wall * 100.0) as f32;
                        if (pct - self.cpu_pct).abs() > 0.05 {
                            self.cpu_pct = pct;
                            changed = true;
                        }
                    }
                }
                self.last_cpu = Some((u.cpu_100ns, now));
                if self.mem_kb != Some(u.private_kb) {
                    self.mem_kb = Some(u.private_kb);
                    changed = true;
                }
            }
        } else if self.mem_kb.is_some() {
            self.mem_kb = None;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn refresh_startup(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async { win::rkey(&["startup", "status", "--json"]) })
                .await;
            let mode = r.ok().and_then(|t| {
                serde_json::from_str::<serde_json::Value>(t.trim())
                    .ok()?
                    .get("startup")?
                    .as_str()
                    .map(String::from)
            });
            let _ = this.update(cx, |this, cx| {
                this.startup = mode;
                this.startup_busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn set_startup(&mut self, args: &'static [&'static str], cx: &mut Context<Self>) {
        self.startup_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { win::rkey(args) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = r {
                    this.show_toast(e, None, cx);
                }
                this.refresh_startup(cx);
            });
        })
        .detach();
    }

    fn refresh_winhotkey(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async { win::rkey(&["import", "winhotkey", "--dry-run", "--json"]) })
                .await;
            let n = r.ok().and_then(|t| {
                serde_json::from_str::<serde_json::Value>(t.trim())
                    .ok()?
                    .get("new")?
                    .as_u64()
            });
            let _ = this.update(cx, |this, cx| {
                this.winhotkey_found = n.map(|n| n as usize);
                cx.notify();
            });
        })
        .detach();
    }

    fn import_winhotkey(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async { win::rkey(&["import", "winhotkey", "--json"]) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let added = r
                    .as_ref()
                    .ok()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim()).ok())
                    .and_then(|v| v.get("added").and_then(|a| a.as_array()).map(|a| a.len()))
                    .unwrap_or(0);
                this.reload(cx);
                this.winhotkey_found = Some(0);
                let msg = match r {
                    Err(e) => e,
                    Ok(_) if added == 0 => "Nothing new to import.".into(),
                    Ok(_) => format!("Imported {added} hotkeys from WinHotKey."),
                };
                this.show_toast(msg, None, cx);
            });
        })
        .detach();
    }

    /// How long an animation lasts: `ms`, or no time at all when rKey's
    /// Animations setting or Windows' Animation effects is off.
    fn motion(&self, ms: u64) -> Duration {
        if self.cfg.settings.animations && win::system_animations() {
            Duration::from_millis(ms)
        } else {
            Duration::from_millis(1)
        }
    }

    // ---------- config ----------

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (cfg, err) = read_config(&self.dir);
        self.cfg = cfg;
        self.load_error = err;
        cx.notify();
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        let path = self.dir.join(CONFIG_FILE);
        if let Err(e) = paths::save_atomic(&path, &self.cfg.to_toml()) {
            self.show_toast(format!("Couldn't save {}: {e}", path.display()), None, cx);
        }
        // The daemon reloads on its own when the file changes.
        cx.notify();
    }

    pub fn show_toast(
        &mut self,
        text: impl Into<SharedString>,
        undo: Option<(usize, Hotkey)>,
        cx: &mut Context<Self>,
    ) {
        self.toast_seq += 1;
        let seq = self.toast_seq;
        self.toast = Some(Toast {
            text: text.into(),
            undo,
            seq,
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(4500))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|t| t.seq == seq) {
                    this.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn selected_index(&self) -> Option<usize> {
        let id = self.selected.as_ref()?;
        self.cfg.hotkeys.iter().position(|h| &h.id == id)
    }

    fn visible(&self) -> Vec<usize> {
        let q = self.query.trim().to_lowercase();
        self.cfg
            .hotkeys
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                q.is_empty()
                    || format!(
                        "{} {} {} {}",
                        h.display_name(),
                        h.keys,
                        h.action.kind().short(),
                        h.action.target()
                    )
                    .to_lowercase()
                    .contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn toggle(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(h) = self.cfg.hotkeys.get_mut(i) {
            h.enabled = !h.enabled;
            let msg = format!(
                "{} is {}.",
                h.display_name(),
                if h.enabled { "on" } else { "off" }
            );
            self.save(cx);
            self.show_toast(msg, None, cx);
        }
    }

    pub fn remove(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.cfg.hotkeys.len() {
            return;
        }
        let h = self.cfg.hotkeys.remove(i);
        self.selected = self
            .cfg
            .hotkeys
            .get(i)
            .or(self.cfg.hotkeys.last())
            .map(|h| h.id.clone());
        self.editor = None;
        self.save(cx);
        let name = h.display_name();
        self.show_toast(format!("Removed {name}."), Some((i, h)), cx);
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(Toast {
            undo: Some((i, h)), ..
        }) = self.toast.take()
        {
            let i = i.min(self.cfg.hotkeys.len());
            self.selected = Some(h.id.clone());
            self.cfg.hotkeys.insert(i, h);
            self.save(cx);
        }
        cx.notify();
    }

    pub fn open_editor(
        &mut self,
        index: Option<usize>,
        preset: Option<Chord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let h = index.and_then(|i| self.cfg.hotkeys.get(i)).cloned();
        if let Some(h) = &h {
            self.selected = Some(h.id.clone());
        }
        self.settings_open = false;
        self.confirm_remove = None;
        self.closing = false;
        self.overlay_seq += 1;
        self.editor = Some(Editor::new(h.as_ref(), preset, window, cx));
        if let Some(e) = &self.editor {
            if index.is_none() && preset.is_none() {
                window.focus(&e.recorder);
            } else {
                window.focus(&self.overlay_focus);
            }
        }
        cx.notify();
    }

    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.list_focus);
        if self.closing
            || (self.editor.is_none() && !self.settings_open && self.confirm_remove.is_none())
        {
            return;
        }
        // Play the closing animation, then remove the dialog. Opening another
        // dialog meanwhile bumps overlay_seq, which cancels this.
        self.closing = true;
        let seq = self.overlay_seq;
        let wait = self.motion(170);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                if this.closing && this.overlay_seq == seq {
                    this.editor = None;
                    this.settings_open = false;
                    this.confirm_remove = None;
                    this.closing = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Whether a dialog is open (and not on its way out). Read by the e2e channel.
    #[cfg_attr(not(feature = "e2e"), allow(dead_code))]
    pub fn dialog_open(&self) -> bool {
        !self.closing
            && (self.editor.is_some() || self.settings_open || self.confirm_remove.is_some())
    }

    /// The confirmation's Remove button: removes the hotkey and closes.
    pub fn confirm_remove_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.confirm_remove.filter(|_| !self.closing) {
            self.remove(i, cx);
            self.close_overlay(window, cx);
        }
    }

    /// Asks before removing a hotkey, in its own small dialog.
    pub fn ask_remove(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i >= self.cfg.hotkeys.len() {
            return;
        }
        self.editor = None;
        self.settings_open = false;
        self.closing = false;
        self.confirm_remove = Some(i);
        self.overlay_seq += 1;
        window.focus(&self.overlay_focus);
        cx.notify();
    }

    /// The editor's verdict: the clash check, plus what the daemon found when
    /// it tried to register these same keys for the hotkey being edited.
    pub fn live_verdict(&self, chord: Option<Chord>, original: Option<&str>) -> Verdict {
        let v = conflict::check(chord, &[], &self.cfg, original);
        if let (Some(id), Some(c)) = (original, chord)
            && self.running
            && self.cfg.get(id).is_some_and(|h| h.keys == c && h.enabled)
            && self.status.as_ref().and_then(|s| s.state_of(id)) == Some(RegState::Taken)
            && v.level() != Level::Bad
        {
            return Verdict::TakenElsewhere;
        }
        v
    }

    /// The verdict for a saved hotkey's row, including what the daemon
    /// found when it tried to register it.
    pub(crate) fn row_verdict(&self, h: &Hotkey) -> Verdict {
        if h.enabled
            && self.running
            && self.status.as_ref().and_then(|s| s.state_of(&h.id)) == Some(RegState::Taken)
        {
            return Verdict::TakenElsewhere;
        }
        conflict::check_saved(h, &self.cfg)
    }
}

// ---------- pieces shared with the editor ----------

/// One option in a set of choices: the chosen one carries the accent border
/// and tint (like the position tiles), the rest are plain outlines.
pub fn choice(b: Button, on: bool, p: &Palette, cx: &App) -> Button {
    if on {
        b.custom(
            ButtonCustomVariant::new(cx)
                .color(p.sel)
                .foreground(p.text)
                .border(p.accent)
                .hover(p.sel)
                .active(p.sel)
                .shadow(false),
        )
    } else {
        b.outline()
    }
}

pub fn keycap(label: AnyElement, p: &Palette, dim: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(sz(24.))
        .h(sz(22.))
        .px(sz(6.))
        .rounded(sz(5.))
        .border_1()
        .border_b_2()
        .border_color(if dim { p.keycap_line } else { p.keycap_edge })
        .when(!dim, |d| d.bg(p.keycap))
        .text_size(ts(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if dim { p.faint } else { p.text })
        .child(label)
}

pub fn keycaps(chord: &Chord, p: &Palette, dim: bool) -> Div {
    h_flex()
        .gap(sz(4.))
        .children(chord.parts().into_iter().map(|part| {
            let label: AnyElement = match part {
                "Win" => svg()
                    .path("icons/rkey-win.svg")
                    .size(sz(11.))
                    .text_color(if dim { p.faint } else { p.text })
                    .into_any_element(),
                "Left" => "←".into_any_element(),
                "Right" => "→".into_any_element(),
                "Up" => "↑".into_any_element(),
                "Down" => "↓".into_any_element(),
                other => other.into_any_element(),
            };
            keycap(label, p, dim)
        }))
}

pub fn action_icon(kind: rkey_core::config::ActionKind) -> Icon {
    use rkey_core::config::ActionKind as K;
    match kind {
        K::Launch => own_icon("app"),
        K::OpenFile => Icon::new(IconName::File),
        K::OpenFolder => Icon::new(IconName::Folder),
        K::OpenUrl => Icon::new(IconName::Globe),
        K::TypeText => own_icon("text"),
        K::Window => own_icon("window"),
        K::Run => Icon::new(IconName::SquareTerminal),
        K::Media => own_icon("volume"),
        K::Desktop => own_icon("desktop"),
    }
}

/// The Target column never gets narrower than this; the others give way.
const TARGET_MIN: f32 = 120.;

/// Height of every control in the toolbar.
const TOOLBAR_H: f32 = 32.;

/// The columns you can resize: Hotkey, Name, Action. Target takes the rest.
const COL_NAMES: [&str; 3] = ["Hotkey", "Name", "Action"];

/// Dragging a column edge: which column, and where the drag started.
#[derive(Clone, Copy)]
struct ColResize {
    col: usize,
    start_x: f32,
    start_w: f32,
}

/// What follows the pointer while a column edge is dragged: nothing.
struct ColDrag;

impl Render for ColDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Width of the column that holds each row's menu button.
const ROW_MENU_W: f32 = 32.;

/// The 26 px box at the start of a row that holds its action icon.
fn icon_slot(icon: AnyElement, p: &Palette) -> Div {
    div()
        .size(sz(26.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(sz(6.))
        .bg(p.panel)
        .border_1()
        .border_color(p.line)
        .child(icon)
}

/// The menu for a row (right-click or its menu button). It acts on the
/// selected row through the list's own actions, so it shows their keys; with
/// nothing selected it offers New hotkey.
fn row_menu(
    this: WeakEntity<SettingsApp>,
    focus: FocusHandle,
    p: Palette,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, cx| {
        let menu = menu.action_context(focus.clone()).min_w(sz(180.));
        let enabled = this.upgrade().and_then(|e| {
            let app = e.read(cx);
            app.selected_index().map(|i| app.cfg.hotkeys[i].enabled)
        });
        let Some(enabled) = enabled else {
            return menu.menu_with_icon("New hotkey", IconName::Plus, Box::new(NewHotkey));
        };
        menu.menu_with_icon("Edit", own_icon("edit"), Box::new(EditSelected))
            .menu_with_icon(
                if enabled { "Turn off" } else { "Turn on" },
                own_icon("power"),
                Box::new(ToggleSelected),
            )
            .separator()
            .item(
                PopupMenuItem::element(move |_, _| {
                    h_flex()
                        .w_full()
                        .gap_2()
                        .justify_between()
                        .text_color(p.bad)
                        .child("Remove")
                        .child(
                            Kbd::new(Keystroke::parse("delete").expect("valid keystroke"))
                                .p_0()
                                .border_0()
                                .bg(gpui::transparent_white()),
                        )
                })
                .icon(own_icon("trash").text_color(p.bad))
                .action(Box::new(RemoveSelected)),
            )
    }
}

fn level_color(level: Level, p: &Palette) -> Hsla {
    match level {
        Level::Bad => p.bad,
        Level::Warn => p.warn,
        Level::Ok => p.ok,
        Level::None => p.faint,
    }
}

// ---------- rendering ----------

const KB_ROWS: [&[&str]; 5] = [
    &[
        "Esc", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    ],
    &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "="],
    &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P", "[", "]"],
    &["A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'"],
    &["Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", "Up"],
];

const LAYERS: [(&str, Mods); 8] = [
    ("Win", Mods::WIN),
    ("Win + Alt", Mods::from_bits(5)),
    ("Win + Shift", Mods::from_bits(9)),
    ("Win + Ctrl", Mods::from_bits(3)),
    ("Ctrl", Mods::CTRL),
    ("Ctrl + Alt", Mods::from_bits(6)),
    ("Ctrl + Shift", Mods::from_bits(10)),
    ("Alt", Mods::ALT),
];

impl SettingsApp {
    fn render_title_bar(
        &self,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let paused = self.status.as_ref().is_some_and(|s| s.paused);
        let (label, dot) = match (self.running, paused) {
            (false, _) => ("Not running", p.faint),
            (true, true) => ("Paused", p.faint),
            (true, false) => ("Running", p.ok),
        };
        let tip = match (self.running, paused) {
            (false, _) => "Start rKey's hotkeys",
            (true, true) => "Turn hotkeys back on",
            (true, false) => "Pause all hotkeys",
        };
        let caption =
            |id: &'static str, glyph: &'static str, area: WindowControlArea, close: bool| {
                div()
                    .id(id)
                    .w(sz(46.))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(win::caption_font())
                    .text_size(px(10.))
                    .text_color(p.text)
                    .window_control_area(area)
                    .when(close, |d| {
                        d.hover(|s| s.bg(p.caption_close).text_color(p.on_caption_close))
                            .active(|s| {
                                s.bg(p.caption_close.opacity(0.85))
                                    .text_color(p.on_caption_close)
                            })
                    })
                    .when(!close, |d| {
                        d.hover(|s| s.bg(p.btn_hover)).active(|s| s.bg(p.btn_press))
                    })
                    .child(glyph)
            };
        let maximized = window.is_maximized();
        h_flex()
            .id("title-bar")
            .flex_shrink_0()
            .h(sz(40.))
            .bg(p.panel)
            .child(
                h_flex()
                    .id("title-drag")
                    .flex_1()
                    .h_full()
                    .justify_between()
                    .pl_3()
                    .pr_2()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        h_flex()
                            .gap_2()
                            .child(img("images/rkey.svg").size(sz(16.)))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("rKey")),
                    )
                    .child(
                        h_flex()
                            .id("daemon-pill")
                            .gap(sz(6.))
                            .px(sz(10.))
                            .py(sz(2.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.line)
                            .bg(p.raised)
                            .text_size(ts(12.))
                            .text_color(p.muted)
                            .cursor_pointer()
                            .hover(|s| s.text_color(p.text))
                            .child(div().size(sz(7.)).rounded_full().bg(dot))
                            .child(label)
                            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.running {
                                    win::start_daemon();
                                } else {
                                    win::send_to_daemon(if paused { "resume" } else { "pause" });
                                }
                                cx.notify();
                            })),
                    ),
            )
            // Windows 11's own caption buttons: 46 px wide, the full height,
            // Segoe Fluent Icons glyphs. The control areas let Windows handle
            // them, so snap layouts still appear over Maximize.
            .child(caption(
                "caption-min",
                "\u{E921}",
                WindowControlArea::Min,
                false,
            ))
            .child(caption(
                "caption-max",
                if maximized { "\u{E923}" } else { "\u{E922}" },
                WindowControlArea::Max,
                false,
            ))
            .child(caption(
                "caption-close",
                "\u{E8BB}",
                WindowControlArea::Close,
                true,
            ))
    }

    fn render_toolbar(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let has_sel = self.view == ViewMode::List && self.selected_index().is_some();
        h_flex()
            .px_3()
            .py_2()
            .gap_1()
            .bg(p.panel)
            .border_b_1()
            .border_color(p.line)
            .child(
                Button::new("new")
                    .primary()
                    .h(sz(TOOLBAR_H))
                    .icon(IconName::Plus)
                    .label("New hotkey")
                    .tooltip("New hotkey (Ctrl+N)")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_editor(None, None, window, cx)),
                    ),
            )
            .child(
                h_flex()
                    .ml_1()
                    .h(sz(TOOLBAR_H))
                    .px(sz(2.))
                    .gap(sz(2.))
                    .rounded(sz(7.))
                    .border_1()
                    .border_color(p.line)
                    .child(
                        Button::new("edit")
                            .ghost()
                            .size(sz(TOOLBAR_H - 6.))
                            .icon(own_icon("edit"))
                            .tooltip("Edit (Enter)")
                            .disabled(!has_sel)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let i = this.selected_index();
                                if i.is_some() {
                                    this.open_editor(i, None, window, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new("remove")
                            .ghost()
                            .size(sz(TOOLBAR_H - 6.))
                            .icon(own_icon("trash"))
                            .tooltip("Remove (Delete)")
                            .disabled(!has_sel)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(i) = this.selected_index() {
                                    this.ask_remove(i, window, cx);
                                }
                            })),
                    ),
            )
            .child(div().flex_1())
            .child(
                div().w(sz(220.)).child(
                    Input::new(&self.search)
                        .h(sz(TOOLBAR_H))
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(
                h_flex()
                    .ml_1()
                    .h(sz(TOOLBAR_H))
                    .px(sz(2.))
                    .gap(sz(2.))
                    .rounded(sz(7.))
                    .border_1()
                    .border_color(p.line)
                    .child(
                        Button::new("view-list")
                            .ghost()
                            .size(sz(TOOLBAR_H - 6.))
                            .icon(own_icon("list"))
                            .tooltip("List")
                            .selected(self.view == ViewMode::List)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.view = ViewMode::List;
                                window.focus(&this.list_focus);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("view-keyboard")
                            .ghost()
                            .size(sz(TOOLBAR_H - 6.))
                            .icon(own_icon("keyboard"))
                            .tooltip("Keyboard: see what's free")
                            .selected(self.view == ViewMode::Keyboard)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.view = ViewMode::Keyboard;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Button::new("settings")
                    .ghost()
                    .size(sz(TOOLBAR_H))
                    .icon(IconName::Settings)
                    .tooltip("Settings (Ctrl+,)")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.editor = None;
                        this.settings_open = true;
                        this.confirm_remove = None;
                        this.closing = false;
                        this.overlay_seq += 1;
                        window.focus(&this.overlay_focus);
                        cx.notify();
                    })),
            )
    }

    fn render_list(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let head = |s: &'static str| {
            div()
                .text_size(ts(12.))
                .text_color(p.faint)
                .font_weight(FontWeight::MEDIUM)
                .child(s)
        };
        let cols = self.cols;
        let header = h_flex()
            .id("list-header")
            .h(sz(32.))
            .px_4()
            .gap_3()
            .border_b_1()
            .border_color(p.line)
            .on_drag_move(cx.listener(|this, e: &DragMoveEvent<ColResize>, _, cx| {
                let Some(r) = this.col_resize else {
                    return;
                };
                let _ = e.drag(cx);
                let dx = (f32::from(e.event.position.x) - r.start_x) / theme::ui_scale();
                let w = (r.start_w + dx).clamp(crate::bounds::COL_MIN[r.col], 640.);
                if (this.cols[r.col] - w).abs() >= 0.5 {
                    this.cols[r.col] = w;
                    this.save_columns_soon(cx);
                    cx.notify();
                }
            }))
            .children((0..3).map(|c| {
                div()
                    .relative()
                    .flex_shrink()
                    .min_w(sz(crate::bounds::COL_MIN[c]))
                    .w(sz(cols[c]))
                    .child(head(COL_NAMES[c]))
                    .child(self.col_handle(c, p, cx))
            }))
            .child(head("Target").flex_1().min_w(sz(TARGET_MIN)))
            .child(head("On").w(sz(40.)).flex_none())
            .child(div().w(sz(ROW_MENU_W)).flex_none());

        let visible = self.visible();
        let rows = visible
            .iter()
            .map(|&i| self.render_row(i, p, cx).into_any_element())
            .collect::<Vec<_>>();
        let empty = visible.is_empty().then(|| {
            let text = if self.query.is_empty() {
                "No hotkeys yet. Choose New hotkey to add one, or import them from WinHotKey in Settings.".to_string()
            } else {
                format!("Nothing matches \u{201C}{}\u{201D}.", self.query)
            };
            div().p_8().text_color(p.faint).child(text)
        });

        let q = self.query.trim().to_lowercase();
        let builtin: Vec<_> = if self.cfg.settings.show_builtin {
            builtins()
                .into_iter()
                .filter(|b| {
                    q.is_empty()
                        || format!("{} {}", b.name, b.chord)
                            .to_lowercase()
                            .contains(&q)
                })
                .collect()
        } else {
            Vec::new()
        };
        let open = self.builtin_open || !q.is_empty();
        let builtin_count = builtin.len();
        let builtin_rows = if open {
            builtin
                .iter()
                .map(|b| {
                    let tip: SharedString = format!(
                        "{} is built into Windows. A hotkey of your own on these keys takes it over.",
                        b.name
                    )
                    .into();
                    h_flex()
                        .h(sz(38.))
                        .px_4()
                        .gap_3()
                        .border_b_1()
                        .border_color(p.line)
                        .text_color(p.faint)
                        .child(
                            h_flex()
                                .w(sz(cols[0]))
                                .overflow_hidden()
                                .flex_shrink().min_w(sz(crate::bounds::COL_MIN[0]))
                                .gap_2()
                                .child(icon_slot(
                                    svg()
                                        .path("icons/rkey-win.svg")
                                        .size(sz(11.))
                                        .text_color(p.faint)
                                        .into_any_element(),
                                    p,
                                ))
                                .child(keycaps(&b.chord, p, true)),
                        )
                        .child(div().w(sz(cols[1])).flex_shrink().min_w(sz(crate::bounds::COL_MIN[1])).truncate().child(b.name))
                        .child(div().w(sz(cols[2])).flex_shrink().min_w(sz(crate::bounds::COL_MIN[2])).truncate().child("Windows"))
                        .child(div().flex_1().min_w(sz(TARGET_MIN)))
                        .child(
                            h_flex().w(sz(40.)).flex_none().justify_center().child(
                                div()
                                    .id(SharedString::from(format!("lock-{}", b.chord)))
                                    .p(sz(4.))
                                    .child(own_icon("lock").small().text_color(p.faint))
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(tip.clone()).build(window, cx)
                                    }),
                            ),
                        )
                        .child(div().w(sz(ROW_MENU_W)).flex_none())
                        .into_any_element()
                })
                .collect()
        } else {
            Vec::new()
        };

        let menu = row_menu(cx.entity().downgrade(), self.list_focus.clone(), *p);
        let list = v_flex()
            .id("hotkey-list")
            .key_context("HotkeyList")
            .track_focus(&self.list_focus)
            .on_action(cx.listener(|this, _: &EditSelected, window, cx| {
                if let Some(i) = this.selected_index() {
                    this.open_editor(Some(i), None, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &RemoveSelected, window, cx| {
                if let Some(i) = this.selected_index() {
                    this.ask_remove(i, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleSelected, _, cx| {
                if let Some(i) = this.selected_index() {
                    this.toggle(i, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.move_selection(-1, cx)))
            .w_full()
            .child(header)
            .children(rows)
            .children(empty)
            .when(builtin_count > 0, |d| {
                d.child(
                    h_flex()
                        .id("builtin-toggle")
                        .h(sz(34.))
                        .px_4()
                        .gap_2()
                        .bg(p.panel)
                        .border_b_1()
                        .border_color(p.line)
                        .text_size(ts(12.))
                        .text_color(p.faint)
                        .cursor_pointer()
                        .hover(|s| s.text_color(p.text))
                        .child(
                            Icon::new(if open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .xsmall(),
                        )
                        .child(format!("Built into Windows ({builtin_count})"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.builtin_open = !this.builtin_open;
                            cx.notify();
                        })),
                )
                .children(builtin_rows)
            });
        // Right-click: anywhere in the list clears the selection first (capture
        // phase), then a row selects itself (bubble phase), so the menu offers
        // that row's actions, or New hotkey when no row was hit.
        div()
            .id("hotkey-list-area")
            .size_full()
            // Keep the resize cursor for the whole drag, not only over the edge.
            .when(self.col_resize.is_some(), |d| d.cursor_col_resize())
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if e.button == MouseButton::Right {
                    this.selected = None;
                    window.focus(&this.list_focus);
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, _: &ColResize, _, cx| {
                this.col_resize = None;
                cx.notify();
            }))
            .child(list.scrollable(ScrollbarAxis::Vertical))
            .context_menu(move |m, window, cx| menu(m, window, cx))
    }

    /// The grab strip on a column's right edge: drag to resize, double-click
    /// to put the column back to its default width.
    fn col_handle(&self, c: usize, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.col_resize.is_some_and(|r| r.col == c);
        div()
            .id(SharedString::from(format!("col-edge-{c}")))
            .group(SharedString::from(format!("col-edge-{c}")))
            .absolute()
            .top_0()
            .bottom_0()
            .right(-sz(9.))
            .w(sz(6.))
            .flex()
            .justify_center()
            .cursor_col_resize()
            .child(
                div()
                    .w(px(1.))
                    .h_full()
                    .bg(if active { p.accent } else { p.line })
                    .group_hover(SharedString::from(format!("col-edge-{c}")), |s| {
                        s.bg(p.accent)
                    }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.col_resize = Some(ColResize {
                        col: c,
                        start_x: f32::from(e.position.x),
                        start_w: this.cols[c],
                    });
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.col_resize = None;
                    cx.notify();
                }),
            )
            .on_drag(
                ColResize {
                    col: c,
                    start_x: 0.,
                    start_w: 0.,
                },
                |_, _, _, cx| cx.new(|_| ColDrag),
            )
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                if e.click_count() >= 2 {
                    this.cols[c] = crate::bounds::COL_DEFAULT[c];
                    this.save_columns_soon(cx);
                    cx.notify();
                }
            }))
    }

    /// Saves the column widths once dragging has paused (columns.json).
    fn save_columns_soon(&mut self, cx: &mut Context<Self>) {
        self.cols_seq += 1;
        let seq = self.cols_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            let _ = this.update(cx, |this, _| {
                if this.cols_seq == seq {
                    crate::bounds::save_columns(&this.dir, this.cols);
                }
            });
        })
        .detach();
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let vis = self.visible();
        if vis.is_empty() {
            return;
        }
        let cur = self
            .selected_index()
            .and_then(|i| vis.iter().position(|&v| v == i));
        let next = match cur {
            Some(c) => (c as isize + delta).clamp(0, vis.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(self.cfg.hotkeys[vis[next]].id.clone());
        cx.notify();
    }

    fn render_row(&self, i: usize, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let h = &self.cfg.hotkeys[i];
        let selected = self.selected.as_deref() == Some(h.id.as_str());
        let verdict = self.row_verdict(h);
        let flag = h.enabled && verdict.flags_row();
        let kind = h.action.kind();
        let target = h.action.target();
        let mono = matches!(
            kind,
            rkey_core::config::ActionKind::Launch
                | rkey_core::config::ActionKind::OpenFile
                | rkey_core::config::ActionKind::OpenFolder
                | rkey_core::config::ActionKind::OpenUrl
                | rkey_core::config::ActionKind::Run
                | rkey_core::config::ActionKind::TypeText
        );
        let id = h.id.clone();
        let msg: SharedString = verdict.message().into();
        let lvl = level_color(verdict.level(), p);
        let dim = !h.enabled;
        let menu = row_menu(cx.entity().downgrade(), self.list_focus.clone(), *p);
        let group: SharedString = format!("row-{}", h.id).into();
        let target_tip: SharedString = target.to_string().into();
        let id_right = h.id.clone();
        let id_menu = h.id.clone();
        h_flex()
            .id(SharedString::from(format!("row-{}", h.id)))
            .group(group.clone())
            .h(sz(46.))
            .px_4()
            .gap_3()
            .border_b_1()
            .border_color(p.line)
            .when(selected, |d| d.bg(p.sel))
            .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.selected = Some(id.clone());
                window.focus(&this.list_focus);
                if e.click_count() >= 2 {
                    let i = this.selected_index();
                    this.open_editor(i, None, window, cx);
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    this.selected = Some(id_right.clone());
                    window.focus(&this.list_focus);
                    cx.notify();
                }),
            )
            .child(
                h_flex()
                    .w(sz(self.cols[0]))
                    .flex_shrink()
                    .min_w(sz(crate::bounds::COL_MIN[0]))
                    .overflow_hidden()
                    .gap_2()
                    .child(icon_slot(
                        action_icon(kind)
                            .small()
                            .text_color(p.muted)
                            .into_any_element(),
                        p,
                    ))
                    .child(keycaps(&h.keys, p, dim)),
            )
            .child(
                h_flex()
                    .w(sz(self.cols[1]))
                    .flex_shrink()
                    .min_w(sz(crate::bounds::COL_MIN[1]))
                    .gap_2()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .when(dim, |d| d.text_color(p.faint))
                            .child(h.display_name()),
                    )
                    .when(flag, |d| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("warn-{}", h.id)))
                                .flex_none()
                                .p(sz(2.))
                                .rounded(sz(4.))
                                .hover(|s| s.bg(lvl.opacity(0.15)))
                                .child(Icon::new(IconName::TriangleAlert).small().text_color(lvl))
                                .tooltip(move |window, cx| {
                                    Tooltip::new(msg.clone()).build(window, cx)
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .w(sz(self.cols[2]))
                    .flex_shrink()
                    .min_w(sz(crate::bounds::COL_MIN[2]))
                    .truncate()
                    .text_color(if dim { p.faint } else { p.muted })
                    .child(kind.short()),
            )
            .child(
                div()
                    .id(SharedString::from(format!("target-{}", h.id)))
                    .flex_1()
                    .min_w(sz(TARGET_MIN))
                    .truncate()
                    .text_color(p.faint)
                    .when(mono, |d| d.font_family("Cascadia Mono").text_size(ts(12.)))
                    .child(target)
                    .when(!target_tip.is_empty(), |d| {
                        d.tooltip(move |window, cx| {
                            Tooltip::new(target_tip.clone()).build(window, cx)
                        })
                    }),
            )
            .child(
                div().w(sz(40.)).flex_none().child(
                    Switch::new(SharedString::from(format!("on-{}", h.id)))
                        .checked(h.enabled)
                        .on_click(cx.listener(move |this, _: &bool, _, cx| this.toggle(i, cx))),
                ),
            )
            .child(
                // Shown on the hovered or selected row. Pressing it selects the
                // row before the menu opens, so the menu acts on this row.
                div()
                    .w(sz(ROW_MENU_W))
                    .flex_none()
                    .when(!selected, |d| {
                        d.opacity(0.).group_hover(group, |s| s.opacity(1.))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.selected = Some(id_menu.clone());
                            window.focus(&this.list_focus);
                            cx.notify();
                        }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("menu-{}", h.id)))
                            .ghost()
                            .icon(IconName::Ellipsis)
                            .tooltip("More")
                            .dropdown_menu_with_anchor(Corner::TopRight, move |m, window, cx| {
                                menu(m, window, cx)
                            }),
                    ),
            )
    }

    fn render_keyboard(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let layer = self.layer;
        let held = |name: &str| match name {
            "Win" => layer.contains(Mods::WIN),
            "Ctrl" => layer.contains(Mods::CTRL),
            "Alt" => layer.contains(Mods::ALT),
            "Shift" => layer.contains(Mods::SHIFT),
            _ => false,
        };
        let builtin = builtins();
        let key = |name: &'static str, cx: &mut Context<Self>| -> AnyElement {
            let Some(vk) = key_from_name(name) else {
                return div().into_any_element();
            };
            let chord = Chord::new(layer, vk);
            let mine = self.cfg.hotkeys.iter().position(|h| h.keys == chord);
            let windows = builtin.iter().find(|b| b.chord == chord).map(|b| b.name);
            let (bg, fg, sub, edge) = match (mine, windows) {
                (Some(i), _) => (
                    p.accent,
                    p.on_accent,
                    self.cfg.hotkeys[i].display_name(),
                    p.accent,
                ),
                (None, Some(w)) => (p.res, p.res_ink, w.to_string(), p.keycap_line),
                (None, None) => (p.keycap, p.text, String::new(), p.keycap_edge),
            };
            let tip: SharedString = format!(
                "{}: {}",
                chord.parts().join(" + "),
                match (mine, windows) {
                    (Some(_), _) => format!("{sub}. Click to edit."),
                    (None, Some(w)) => format!("Windows uses it for {w}. Click to take it over."),
                    (None, None) => "free. Click to bind it.".into(),
                }
            )
            .into();
            let legend = match name {
                "Up" => "↑",
                other => other,
            };
            v_flex()
                .id(SharedString::from(format!("k-{name}")))
                .flex_1()
                .min_w_0()
                .h(sz(52.))
                .p(sz(6.))
                .justify_between()
                .rounded(sz(7.))
                .bg(bg)
                .text_color(fg)
                .border_1()
                .border_b_2()
                .border_color(edge)
                .cursor_pointer()
                .hover(|s| s.opacity(0.88))
                .child(
                    div()
                        .text_size(ts(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(legend),
                )
                .child(
                    div()
                        .w_full()
                        .text_size(ts(10.))
                        .line_height(sz(12.))
                        .truncate()
                        .child(sub),
                )
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, window, cx| match mine {
                    Some(i) => this.open_editor(Some(i), None, window, cx),
                    None => this.open_editor(None, Some(chord), window, cx),
                }))
                .into_any_element()
        };
        let modkey = |name: &'static str, grow: f32| -> AnyElement {
            let on = held(name);
            div()
                .flex_grow()
                .flex_basis(relative(0.))
                .min_w(sz(40. * grow))
                .h(sz(52.))
                .p(sz(6.))
                .rounded(sz(7.))
                .text_size(ts(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(on, |d| d.bg(p.text).text_color(p.bg))
                .when(!on, |d| {
                    d.border_1().border_color(p.keycap_line).text_color(p.faint)
                })
                .child(name)
                .into_any_element()
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        for (r, keys) in KB_ROWS.iter().enumerate() {
            let mut row = h_flex().gap(sz(6.));
            match r {
                2 => row = row.child(modkey("Tab", 1.5)),
                3 => row = row.child(modkey("Caps", 1.8)),
                4 => row = row.child(modkey("Shift", 2.2)),
                _ => {}
            }
            for k in keys.iter() {
                row = row.child(key(k, cx));
            }
            rows.push(row.into_any_element());
        }
        rows.push(
            h_flex()
                .gap(sz(6.))
                .child(modkey("Ctrl", 1.5))
                .child(modkey("Win", 1.5))
                .child(modkey("Alt", 1.5))
                .child(
                    div()
                        .flex_grow()
                        .min_w(sz(220.))
                        .h(sz(52.))
                        .rounded(sz(7.))
                        .border_1()
                        .border_color(p.keycap_line),
                )
                .child(key("Left", cx))
                .child(key("Down", cx))
                .child(key("Right", cx))
                .into_any_element(),
        );
        let count = |m: Mods| self.cfg.hotkeys.iter().filter(|h| h.keys.mods == m).count();
        v_flex()
            .id("keyboard-view")
            .w_full()
            .p_4()
            .gap_3()
            .child(
                h_flex()
                    .gap(sz(6.))
                    .flex_wrap()
                    .child(
                        div()
                            .text_size(ts(12.))
                            .text_color(p.faint)
                            .mr_1()
                            .child("Holding"),
                    )
                    .children(LAYERS.iter().map(|(label, m)| {
                        let m = *m;
                        choice(
                            Button::new(SharedString::from(format!("layer-{label}"))),
                            layer == m,
                            p,
                            cx,
                        )
                        .label(format!("{label}  {}", count(m)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.layer = m;
                            cx.notify();
                        }))
                    })),
            )
            .child(
                v_flex()
                    .gap(sz(6.))
                    .p_3()
                    .max_w(sz(940.))
                    .rounded(sz(10.))
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.line)
                    .children(rows),
            )
            .child(
                h_flex()
                    .gap_4()
                    .text_size(ts(12.))
                    .text_color(p.faint)
                    .child(legend(p.accent, "Yours: click to edit", p))
                    .child(legend(p.res, "Windows uses it: click to take it over", p))
                    .child(legend(p.keycap, "Free: click to bind", p)),
            )
            .scrollable(ScrollbarAxis::Vertical)
    }

    fn render_status(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.cfg.hotkeys.iter().filter(|h| h.enabled).count();
        let paused = self.status.as_ref().is_some_and(|s| s.paused);
        let mem = match (self.running, self.mem_kb) {
            (true, Some(kb)) => format!(
                "rkey.exe {:.1} MB, {:.0} % CPU",
                kb as f64 / 1024.0,
                self.cpu_pct
            ),
            (true, None) => "rkey.exe running".into(),
            (false, _) => "rkey.exe isn't running".into(),
        };
        let startup = match self.startup.as_deref() {
            Some("elevated") => "Starts at sign-in, works in admin windows",
            Some("on") => "Starts at sign-in",
            Some("service") => "Started by the rKey service",
            Some("service-elevated") => "Started by the rKey service, works in admin windows",
            Some("store") => "Starts at sign-in (Windows Settings \u{203A} Apps \u{203A} Startup)",
            Some("off") => "Doesn\u{2019}t start at sign-in",
            _ => "",
        };
        h_flex()
            .h(sz(28.))
            .px_3()
            .gap_4()
            .bg(p.panel)
            .border_t_1()
            .border_color(p.line)
            .text_size(ts(12.))
            .text_color(p.faint)
            .child(mem)
            .child(format!(
                "{} of {} hotkeys on",
                if paused { 0 } else { on },
                self.cfg.hotkeys.len()
            ))
            .when_some(self.load_error.clone(), |d, e| {
                // TOML errors run over several lines: show the first, and all
                // of it on hover.
                let first: SharedString = e.lines().next().unwrap_or_default().to_string().into();
                let full: SharedString = e.into();
                d.child(
                    div()
                        .id("load-error")
                        .min_w_0()
                        .text_color(p.bad)
                        .truncate()
                        .child(first)
                        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx)),
                )
            })
            .child(
                div()
                    .id("startup-link")
                    .cursor_pointer()
                    .hover(|s| s.text_color(p.text))
                    .child(startup)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.editor = None;
                        this.settings_open = true;
                        this.confirm_remove = None;
                        this.closing = false;
                        this.overlay_seq += 1;
                        window.focus(&this.overlay_focus);
                        cx.notify();
                    })),
            )
    }

    fn render_settings(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |title: &'static str, help: &'static str, control: AnyElement| {
            h_flex()
                .gap_4()
                .justify_between()
                .child(
                    v_flex()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::MEDIUM).child(title))
                        .when(!help.is_empty(), |d| {
                            d.child(div().text_size(ts(12.)).text_color(p.faint).child(help))
                        }),
                )
                .child(div().flex_none().child(control))
        };
        let section =
            |title: &'static str| div().font_weight(FontWeight::SEMIBOLD).mt_2().child(title);
        let mode = self.cfg.settings.theme;
        let mode_btn = |label: &'static str, m: ThemeMode, cx: &mut Context<Self>| {
            choice(
                Button::new(SharedString::from(format!("mode-{label}"))),
                mode == m,
                p,
                cx,
            )
            .label(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cfg.settings.theme = m;
                theme::apply(&this.cfg.settings, window, cx);
                this.save(cx);
            }))
        };
        let found = self.winhotkey_found;
        let dir = self.dir.clone();

        // Accent: Windows' own, then the presets.
        let accent_now = self.cfg.settings.accent.clone();
        let mut swatches: Vec<(String, &'static str, Option<u32>)> =
            vec![("windows".into(), "Windows accent", theme::windows_accent())];
        swatches.extend(
            theme::ACCENTS
                .iter()
                .map(|(n, c)| (format!("#{c:06X}"), *n, Some(*c))),
        );
        let accent_row =
            h_flex()
                .gap(sz(6.))
                .children(swatches.into_iter().map(|(value, name, color)| {
                    let on = accent_now.eq_ignore_ascii_case(&value);
                    let fill: Hsla = color.map(|c| gpui::rgb(c).into()).unwrap_or(p.accent);
                    div()
                        .id(SharedString::from(format!("accent-{name}")))
                        .size(sz(24.))
                        .flex_none()
                        .rounded_full()
                        .border_2()
                        .border_color(if on {
                            p.text
                        } else {
                            gpui::transparent_black()
                        })
                        .p(sz(2.))
                        .cursor_pointer()
                        .child(div().size_full().rounded_full().bg(fill).when(
                            value == "windows",
                            |d| {
                                // Marks "follow Windows" apart from the presets.
                                d.flex().items_center().justify_center().child(
                                    div()
                                        .size(sz(6.))
                                        .rounded_full()
                                        .bg(gpui::white().opacity(0.85)),
                                )
                            },
                        ))
                        .tooltip(move |window, cx| Tooltip::new(name).build(window, cx))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.cfg.settings.accent = value.clone();
                            theme::apply(&this.cfg.settings, window, cx);
                            this.save(cx);
                        }))
                }));

        let scale_now = self.cfg.settings.ui_scale;
        let scale_btn = |v: u32, cx: &mut Context<Self>| {
            choice(
                Button::new(SharedString::from(format!("scale-{v}"))),
                scale_now == v,
                p,
                cx,
            )
            .label(format!("{v} %"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cfg.settings.ui_scale = v;
                theme::apply(&this.cfg.settings, window, cx);
                this.save(cx);
            }))
        };
        let text_now = self.cfg.settings.text_size;
        let text_btn = |label: &'static str, v: TextSize, cx: &mut Context<Self>| {
            choice(
                Button::new(SharedString::from(format!("text-{label}"))),
                text_now == v,
                p,
                cx,
            )
            .label(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cfg.settings.text_size = v;
                theme::apply(&this.cfg.settings, window, cx);
                this.save(cx);
            }))
        };

        v_flex()
            .gap_3()
            .child(section("Starts with Windows"))
            .child(self.render_startup_choices(p, cx))
            .child(section("Appearance"))
            .child(row(
                "Mode",
                "System follows Windows and switches when it does.",
                h_flex()
                    .gap_1()
                    .child(mode_btn("System", ThemeMode::System, cx))
                    .child(mode_btn("Light", ThemeMode::Light, cx))
                    .child(mode_btn("Dark", ThemeMode::Dark, cx))
                    .into_any_element(),
            ))
            .child(row("Accent colour", "Buttons, selection and focus rings.", accent_row.into_any_element()))
            .child(row(
                "Interface size",
                "Makes everything in this window bigger or smaller.",
                h_flex()
                    .gap_1()
                    .child(scale_btn(90, cx))
                    .child(scale_btn(100, cx))
                    .child(scale_btn(110, cx))
                    .child(scale_btn(125, cx))
                    .into_any_element(),
            ))
            .child(row(
                "Text size",
                "",
                h_flex()
                    .gap_1()
                    .child(text_btn("Small", TextSize::Small, cx))
                    .child(text_btn("Default", TextSize::Default, cx))
                    .child(text_btn("Large", TextSize::Large, cx))
                    .into_any_element(),
            ))
            .child(row(
                "Animations",
                "Dialogs and views ease in. Off here, or with Windows' Animation effects off, nothing moves.",
                Switch::new("s-animations")
                    .checked(self.cfg.settings.animations)
                    .on_click(cx.listener(|this, _: &bool, _, cx| {
                        this.cfg.settings.animations = !this.cfg.settings.animations;
                        this.save(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                "Show Windows' own shortcuts in the list",
                "",
                Switch::new("s-builtin")
                    .checked(self.cfg.settings.show_builtin)
                    .on_click(cx.listener(|this, _: &bool, _, cx| {
                        this.cfg.settings.show_builtin = !this.cfg.settings.show_builtin;
                        this.save(cx);
                    }))
                    .into_any_element(),
            ))
            .child(row(
                "Say rKey is still running when I close this window",
                "A notification from the tray icon, so you know your hotkeys still work.",
                Switch::new("s-close-notice")
                    .checked(self.cfg.settings.close_notice)
                    .on_click(cx.listener(|this, _: &bool, _, cx| {
                        this.cfg.settings.close_notice = !this.cfg.settings.close_notice;
                        this.save(cx);
                    }))
                    .into_any_element(),
            ))
            .child(section("WinHotKey"))
            .child(match found {
                Some(n) if n > 0 => row(
                    "Import from WinHotKey",
                    "Copies your WinHotKey hotkeys into rKey. Then turn off WinHotKey's \u{201C}Run on Windows startup\u{201D} so the two don't fight over the same keys.",
                    Button::new("import")
                        .primary()
                        .label(format!("Import {n} hotkeys"))
                        .on_click(cx.listener(|this, _, _, cx| this.import_winhotkey(cx)))
                        .into_any_element(),
                ),
                Some(_) => row("Nothing to import", "Every WinHotKey hotkey is already in rKey.", div().into_any_element()),
                None => row("WinHotKey not found", "There are no WinHotKey hotkeys for this user.", div().into_any_element()),
            })
            .child(section("Config file"))
            .child(row(
                "config.toml",
                "rKey reloads it the moment it changes, so you can edit it by hand too.",
                Button::new("open-folder")
                    .outline()
                    .icon(IconName::FolderOpen)
                    .label("Open folder")
                    .on_click(move |_, _, _| {
                        let folder = win::data_folder_for_explorer(&dir);
                        let _ = std::process::Command::new("explorer.exe").arg(folder).spawn();
                    })
                    .into_any_element(),
            ))
            .child(section("About"))
            .child(self.render_about(p))
    }

    fn render_about(&self, p: &Palette) -> AnyElement {
        const REPO: &str = "https://github.com/TriptoAfsin/rKey";
        let link = |id: &'static str, label: &'static str, icon: IconName, url: String| {
            Button::new(id)
                .ghost()
                .icon(icon)
                .label(label)
                .on_click(move |_, _, _| {
                    let _ = std::process::Command::new("explorer.exe").arg(&url).spawn();
                })
        };
        let build = if win::packaged() {
            "Microsoft Store"
        } else {
            "GitHub release"
        };
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .child(img("images/rkey.svg").size(sz(44.)).flex_none())
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_baseline()
                                    .child(div().text_size(ts(16.)).font_weight(FontWeight::SEMIBOLD).child("rKey"))
                                    .child(
                                        div()
                                            .text_color(p.faint)
                                            .child(format!("{} \u{00B7} {build}", env!("CARGO_PKG_VERSION"))),
                                    ),
                            )
                            .child(div().text_size(ts(12.)).text_color(p.muted).child(
                                "Global hotkeys for Windows. Free and open source, under the GPL 3.0 licence.",
                            )),
                    ),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_1()
                    .child(link(
                        "about-docs",
                        "Docs",
                        IconName::BookOpen,
                        format!("{REPO}#readme"),
                    ))
                    .child(link("about-repo", "GitHub", IconName::GitHub, REPO.to_string()))
                    .child(link(
                        "about-notes",
                        "What's new",
                        IconName::ExternalLink,
                        format!("{REPO}/releases"),
                    ))
                    .child(link(
                        "about-issue",
                        "Report a problem",
                        IconName::ExternalLink,
                        format!("{REPO}/issues/new"),
                    ))
                    .child(link(
                        "about-privacy",
                        "Privacy",
                        IconName::ExternalLink,
                        format!("{REPO}/blob/main/PRIVACY.md"),
                    ))
                    .child(link(
                        "about-terms",
                        "Terms",
                        IconName::ExternalLink,
                        format!("{REPO}/blob/main/TERMS.md"),
                    ))
                    .child(link(
                        "about-licence",
                        "Licence",
                        IconName::ExternalLink,
                        format!("{REPO}/blob/main/LICENSE"),
                    )),
            )
            .into_any_element()
    }

    fn render_startup_choices(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        const CHOICES: [(&str, &str, &str, &[&str]); 5] = [
            (
                "off",
                "Don't start with Windows",
                "Start rKey yourself when you want it.",
                &["startup", "disable"],
            ),
            (
                "on",
                "When I sign in",
                "Starts the small rkey.exe when you sign in. No admin rights needed.",
                &["startup", "enable"],
            ),
            (
                "elevated",
                "When I sign in, with admin rights",
                "Also works in admin windows. Uses Task Scheduler, so Windows asks for admin once, never at sign-in.",
                &["startup", "enable", "--elevated"],
            ),
            (
                "service",
                "As a Windows service",
                "The rKey service starts with Windows, starts rKey for whoever signs in, and restarts it if it ever stops. Windows asks for admin once.",
                &["startup", "enable", "--service"],
            ),
            (
                "service-elevated",
                "As a Windows service, with admin rights",
                "Same, and rKey also works in admin windows.",
                &["startup", "enable", "--service", "--elevated"],
            ),
        ];
        let current = self.startup.clone();
        let busy = self.startup_busy;
        if current.as_deref() == Some("store") {
            return v_flex()
                .gap_2()
                .child(
                    div()
                        .text_size(ts(12.))
                        .text_color(p.faint)
                        .child("Windows starts rKey's hotkeys when you sign in. You can turn that off in Windows Settings, under Apps \u{203A} Startup."),
                )
                .child(
                    h_flex().child(
                        Button::new("open-startup-apps")
                            .outline()
                            .icon(IconName::ExternalLink)
                            .label("Open Startup apps")
                            .on_click(|_, _, _| {
                                let _ = std::process::Command::new("explorer.exe").arg("ms-settings:startupapps").spawn();
                            }),
                    ),
                )
                .into_any_element();
        }
        v_flex()
            .gap_1()
            .children(CHOICES.iter().map(|(id, title, help, args)| {
                let on = current.as_deref() == Some(*id);
                let args: &'static [&'static str] = args;
                h_flex()
                    .id(SharedString::from(format!("startup-{id}")))
                    .items_start()
                    .gap_3()
                    .p_2()
                    .rounded(sz(8.))
                    .border_1()
                    .border_color(if on { p.accent } else { p.line })
                    .when(on, |d| d.bg(p.sel))
                    .when(!on && !busy, |d| {
                        d.hover(|s| s.bg(p.hover)).cursor_pointer()
                    })
                    .when(busy, |d| d.opacity(0.6))
                    .child(
                        div()
                            .mt(sz(3.))
                            .size(sz(14.))
                            .flex_none()
                            .rounded_full()
                            .border_1()
                            .border_color(if on { p.accent } else { p.faint })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(on, |d| {
                                d.child(div().size(sz(6.)).rounded_full().bg(p.accent))
                            }),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(*title))
                            .child(div().text_size(ts(12.)).text_color(p.faint).child(*help)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !on && !this.startup_busy {
                            this.set_startup(args, cx);
                        }
                    }))
            }))
            .when(busy, |d| {
                d.child(
                    div()
                        .text_size(ts(12.))
                        .text_color(p.faint)
                        .child("Changing it\u{2026} Windows may ask for admin rights."),
                )
            })
            .into_any_element()
    }

    fn render_overlay(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (title, body, width): (&str, AnyElement, f32) = if let Some(i) = self.confirm_remove {
            let (name, keys) = self
                .cfg
                .hotkeys
                .get(i)
                .map(|h| (h.display_name(), h.keys.to_string().replace('+', " + ")))
                .unwrap_or_default();
            (
                "Remove hotkey",
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                            .child(div().text_color(p.faint).child(keys)),
                    )
                    .child(div().text_color(p.muted).child(
                        "rKey stops listening for these keys. You can undo this right after.",
                    ))
                    .into_any_element(),
                420.,
            )
        } else if self.editor.is_some() {
            let new = self
                .editor
                .as_ref()
                .is_some_and(|e| e.original_id.is_none());
            (
                if new { "New hotkey" } else { "Edit hotkey" },
                self.render_editor(p, window, cx).into_any_element(),
                480.,
            )
        } else if self.settings_open {
            (
                "Settings",
                self.render_settings(p, cx).into_any_element(),
                560.,
            )
        } else {
            return None;
        };
        let footer =
            if self.confirm_remove.is_some() {
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("confirm-cancel")
                            .outline()
                            .label("Keep it")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("confirm-remove")
                            .danger()
                            .label("Remove")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_remove_now(window, cx)
                            })),
                    )
                    .into_any_element()
            } else if self.editor.is_some() {
                self.render_editor_footer(p, cx).into_any_element()
            } else {
                h_flex()
                    .justify_end()
                    .child(Button::new("done").primary().label("Done").on_click(
                        cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
                    ))
                    .into_any_element()
            };
        let seq = self.overlay_seq;
        // In: the backdrop fades in and the dialog rises 12 px. Out (closing):
        // the reverse, a little quicker.
        let out = self.closing;
        let (backdrop_anim, dialog_anim) = if out {
            (
                Animation::new(self.motion(150)).with_easing(|t: f32| t * t),
                Animation::new(self.motion(150)).with_easing(|t: f32| t * t),
            )
        } else {
            (
                Animation::new(self.motion(140)).with_easing(|t: f32| 1.0 - (1.0 - t).powi(3)),
                Animation::new(self.motion(220)).with_easing(|t: f32| 1.0 - (1.0 - t).powi(5)),
            )
        };
        let phase = if out { "out" } else { "in" };
        Some(
            div()
                .id("scrim")
                .absolute()
                .inset_0()
                .bg(p.scrim)
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .on_click(cx.listener(|_, _, _, _| {}))
                .child(
                    v_flex()
                        .id("dialog")
                        .key_context("RKeyOverlay")
                        .track_focus(&self.overlay_focus)
                        .on_action(cx.listener(|this, _: &CloseOverlay, window, cx| {
                            this.close_overlay(window, cx)
                        }))
                        .on_action(cx.listener(|this, _: &SaveEditor, window, cx| {
                            if this.editor.is_some() {
                                this.save_editor(window, cx);
                            }
                        }))
                        .w(sz(width))
                        .max_h(relative(0.92))
                        .bg(p.raised)
                        .rounded(sz(10.))
                        .border_1()
                        .border_color(p.line)
                        .shadow_lg()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .px_4()
                                .pt_4()
                                .pb_2()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(ts(16.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                )
                                .child(
                                    Button::new("close-dialog")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Close)
                                        .tooltip("Close (Esc)")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.close_overlay(window, cx)
                                        })),
                                ),
                        )
                        .child(
                            div().flex_1().min_h_0().child(
                                div()
                                    .id("dialog-body")
                                    .px_4()
                                    .pb_4()
                                    .child(body)
                                    .scrollable(ScrollbarAxis::Vertical),
                            ),
                        )
                        .child(
                            div()
                                .px_4()
                                .py_3()
                                .border_t_1()
                                .border_color(p.line)
                                .child(footer),
                        )
                        .with_animation(
                            SharedString::from(format!("dialog-{phase}-{seq}")),
                            dialog_anim,
                            move |el, t| {
                                if out {
                                    el.opacity(1.0 - t).mt(sz(t * 8.0))
                                } else {
                                    el.opacity(t).mt(sz((1.0 - t) * 12.0))
                                }
                            },
                        ),
                )
                .with_animation(
                    SharedString::from(format!("backdrop-{phase}-{seq}")),
                    backdrop_anim,
                    move |el, t| el.opacity(if out { 1.0 - t } else { t }),
                )
                .into_any_element(),
        )
    }

    fn render_toast(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.toast.as_ref()?;
        let toast_in =
            Animation::new(self.motion(200)).with_easing(|t: f32| 1.0 - (1.0 - t).powi(4));
        Some(
            div()
                .absolute()
                .bottom(sz(40.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    h_flex()
                        .gap_3()
                        .pl_4()
                        .pr_2()
                        .py_2()
                        .rounded(sz(8.))
                        .bg(p.text)
                        .text_color(p.bg)
                        .text_size(ts(12.5))
                        .shadow_lg()
                        .child(t.text.clone())
                        .when(t.undo.is_some(), |d| {
                            d.child(
                                div()
                                    .id("undo")
                                    .px_2()
                                    .py_1()
                                    .rounded(sz(5.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .underline()
                                    .cursor_pointer()
                                    .child("Undo")
                                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
                            )
                        }),
                )
                .with_animation(("toast-in", t.seq as usize), toast_in, |el, a| {
                    el.opacity(a).mb(sz((1.0 - a) * 8.0))
                })
                .into_any_element(),
        )
    }
}

fn legend(color: Hsla, text: &'static str, p: &Palette) -> impl IntoElement {
    h_flex()
        .gap(sz(6.))
        .child(
            div()
                .size(sz(12.))
                .rounded(sz(3.))
                .bg(color)
                .border_1()
                .border_color(p.keycap_line),
        )
        .child(text)
}

#[cfg(feature = "e2e")]
impl SettingsApp {
    pub fn e2e_state(&self, cx: &App) -> serde_json::Value {
        use serde_json::json;
        let hotkeys: Vec<_> = self
            .cfg
            .hotkeys
            .iter()
            .map(|h| {
                let v = self.row_verdict(h);
                json!({
                    "id": h.id, "keys": h.keys.to_string(), "name": h.display_name(),
                    "enabled": h.enabled, "action": h.action.kind().short(),
                    "flagged": h.enabled && v.flags_row(), "verdict": v.message(),
                })
            })
            .collect();
        let editor = self.editor.as_ref().map(|e| {
            let v = self.live_verdict(e.chord(), e.original_id.as_deref());
            json!({
                "keys": e.chord().map(|c| c.to_string()), "kind": e.kind.short(),
                "verdict": v.message(), "level": format!("{:?}", v.level()).to_lowercase(),
                "can_save": v.can_save(), "op": format!("{:?}", e.op),
                "name": e.name.read(cx).value().to_string(),
            })
        });
        let confirm = self
            .confirm_remove
            .filter(|_| self.dialog_open())
            .and_then(|i| self.cfg.hotkeys.get(i))
            .map(|h| h.id.clone());
        json!({
            "confirm_remove": confirm,
            "view": if self.view == ViewMode::Keyboard { "keyboard" } else { "list" },
            "theme": format!("{:?}", self.cfg.settings.theme).to_lowercase(),
            "dark": theme::get(cx).dark,
            "selected": self.selected, "editor": if self.dialog_open() { editor } else { None }, "settings_open": self.settings_open,
            "toast": self.toast.as_ref().map(|t| t.text.to_string()),
            "running": self.running, "hotkeys": hotkeys,
        })
    }

    pub fn e2e_undo(&mut self, cx: &mut Context<Self>) {
        self.undo(cx);
    }

    pub fn e2e_set_view(&mut self, keyboard: bool, cx: &mut Context<Self>) {
        self.view = if keyboard {
            ViewMode::Keyboard
        } else {
            ViewMode::List
        };
        cx.notify();
    }

    pub fn e2e_open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor = None;
        self.settings_open = true;
        self.overlay_seq += 1;
        window.focus(&self.overlay_focus);
        cx.notify();
    }
}

impl Focusable for SettingsApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::get(cx);
        let view_in =
            Animation::new(self.motion(160)).with_easing(|t: f32| 1.0 - (1.0 - t).powi(3));
        let body = match self.view {
            ViewMode::List => div()
                .size_full()
                .child(self.render_list(&p, cx))
                .with_animation("view-list-in", view_in, |el, t| el.opacity(t))
                .into_any_element(),
            ViewMode::Keyboard => div()
                .size_full()
                .child(self.render_keyboard(&p, cx))
                .with_animation("view-keyboard-in", view_in, |el, t| el.opacity(t))
                .into_any_element(),
        };
        let overlay = self.render_overlay(&p, window, cx);
        let toast = self.render_toast(&p, cx);
        v_flex()
            .key_context("RKey")
            .on_action(cx.listener(|this, _: &NewHotkey, window, cx| {
                this.open_editor(None, None, window, cx)
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.search.update(cx, |s, cx| s.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.editor = None;
                this.settings_open = true;
                this.overlay_seq += 1;
                window.focus(&this.overlay_focus);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ReloadConfig, _, cx| {
                this.reload(cx);
                win::send_to_daemon("reload");
                this.show_toast("Reloaded config.toml.", None, cx);
            }))
            .size_full()
            .bg(p.bg)
            .text_color(p.text)
            .text_size(ts(13.))
            .font_family("Segoe UI")
            .child(self.render_title_bar(&p, window, cx))
            // Dialogs and the toast cover everything below the title bar, never
            // the bar itself, so the window can always be dragged, snapped or
            // moved to another monitor.
            // Focus is tracked below the title bar only. In gpui 0.2.2 on Windows a
            // press inside a focus-tracking element counts as handled, and the
            // title bar's press then never reaches Windows, so the window can't be
            // dragged (Kitab's patch_gpui.py, patch 6, explains the same thing).
            .child(
                div()
                    .track_focus(&self.focus)
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .size_full()
                            .child(self.render_toolbar(&p, cx))
                            .child(div().flex_1().min_h_0().child(body))
                            .child(self.render_status(&p, cx)),
                    )
                    .children(overlay)
                    .children(toast),
            )
    }
}
