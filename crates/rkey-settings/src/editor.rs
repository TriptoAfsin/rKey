// SPDX-License-Identifier: GPL-3.0-or-later
//! The edit dialog (DESIGN.md, "Edit dialog"), in WinHotKey's order:
//! description, the keys, what rKey should do, its fields, then Advanced.

use gpui::AppContext;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState};
use gpui_component::select::{Select, SelectEvent, SelectState};
use gpui_component::{Disableable, IconName, IndexPath, Sizable, h_flex, v_flex};
use rkey_core::config::{
    Action, ActionKind, CustomRect, Hotkey, IfRunning, MediaOp, Show, TypeMethod, WindowOp,
};
use rkey_core::conflict::{self, Level};
use rkey_core::keys::{Chord, KEYS, Mods, key_from_name};
use rkey_core::template::PLACEHOLDERS;

use crate::app::{SettingsApp, choice, keycaps, own_icon};
use crate::theme::Palette;
use crate::win;

type Choice = Entity<SelectState<Vec<SharedString>>>;

pub struct Editor {
    pub original_id: Option<String>,
    pub mods: Mods,
    pub vk: Option<u16>,
    pub enabled: bool,
    pub kind: ActionKind,
    pub name: Entity<InputState>,
    pub path: Entity<InputState>,
    pub args: Entity<InputState>,
    pub start_in: Entity<InputState>,
    pub url: Entity<InputState>,
    pub command: Entity<InputState>,
    pub text: Entity<InputState>,
    pub only_in: Entity<InputState>,
    pub kind_select: Choice,
    pub key_select: Choice,
    pub show: Show,
    pub if_running: IfRunning,
    pub admin: bool,
    pub hidden: bool,
    pub method: TypeMethod,
    pub op: WindowOp,
    pub place: Option<WindowOp>,
    pub custom: Option<CustomRect>,
    pub media: MediaOp,
    pub advanced: bool,
    pub confirm_delete: bool,
    pub capturing: bool,
    pub recorder: FocusHandle,
}

fn input(
    window: &mut Window,
    cx: &mut Context<SettingsApp>,
    value: &str,
    placeholder: &str,
) -> Entity<InputState> {
    let value = value.to_string();
    let placeholder = placeholder.to_string();
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}

fn key_names() -> Vec<SharedString> {
    let mut seen = std::collections::HashSet::new();
    KEYS.iter()
        .filter(|(_, vk)| seen.insert(*vk))
        .map(|(n, _)| SharedString::from(*n))
        .collect()
}

impl Editor {
    pub fn new(
        h: Option<&Hotkey>,
        preset: Option<Chord>,
        window: &mut Window,
        cx: &mut Context<SettingsApp>,
    ) -> Self {
        let chord = h.map(|h| h.keys).or(preset);
        let action = h
            .map(|h| h.action.clone())
            .unwrap_or_else(|| ActionKind::Launch.blank());
        let kind = action.kind();
        let (mut path, mut args, mut start_in, mut url, mut command, mut text) = (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        );
        let (mut show, mut if_running, mut admin, mut hidden, mut method) = (
            Show::Normal,
            IfRunning::Switch,
            false,
            false,
            TypeMethod::Keys,
        );
        let (mut op, mut place, mut custom, mut media) =
            (WindowOp::Maximize, None, None, MediaOp::Mute);
        match &action {
            Action::Launch {
                path: p,
                args: a,
                start_in: s,
                show: sh,
                if_running: ir,
                admin: ad,
                place: pl,
                custom: c,
            } => {
                path = p.clone();
                args = a.clone();
                start_in = s.clone();
                show = *sh;
                if_running = *ir;
                admin = *ad;
                place = *pl;
                custom = *c;
            }
            Action::OpenFile { path: p } | Action::OpenFolder { path: p } => path = p.clone(),
            Action::OpenUrl { url: u } => url = u.clone(),
            Action::TypeText { text: t, method: m } => {
                text = t.clone();
                method = *m;
            }
            Action::Window { op: o, custom: c } => {
                op = *o;
                custom = *c;
            }
            Action::Run {
                command: c,
                hidden: hd,
            } => {
                command = c.clone();
                hidden = *hd;
            }
            Action::Media { op: m } => media = *m,
            Action::Desktop => {}
        }
        let kinds: Vec<SharedString> = ActionKind::ALL
            .iter()
            .map(|k| SharedString::from(k.label()))
            .collect();
        let kind_ix = ActionKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        let kind_select = cx
            .new(|cx| SelectState::new(kinds, Some(IndexPath::default().row(kind_ix)), window, cx));
        let names = key_names();
        let key_ix = chord.and_then(|c| names.iter().position(|n| key_from_name(n) == Some(c.vk)));
        let key_select = cx.new(|cx| {
            SelectState::new(
                names,
                key_ix.map(|i| IndexPath::default().row(i)),
                window,
                cx,
            )
            .searchable(true)
        });

        cx.subscribe_in(
            &kind_select,
            window,
            |this: &mut SettingsApp, _, e: &SelectEvent<Vec<SharedString>>, _, cx| {
                if let SelectEvent::Confirm(Some(label)) = e
                    && let Some(ed) = this.editor.as_mut()
                    && let Some(k) = ActionKind::ALL.iter().find(|k| k.label() == label.as_ref())
                {
                    ed.kind = *k;
                    cx.notify();
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &key_select,
            window,
            |this: &mut SettingsApp, _, e: &SelectEvent<Vec<SharedString>>, _, cx| {
                if let SelectEvent::Confirm(Some(name)) = e
                    && let Some(ed) = this.editor.as_mut()
                {
                    ed.vk = key_from_name(name);
                    cx.notify();
                }
            },
        )
        .detach();

        let text_state = {
            let t = text.clone();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .multi_line()
                    .rows(3)
                    .placeholder("The text to type")
                    .default_value(t)
            })
        };
        Editor {
            original_id: h.map(|h| h.id.clone()),
            mods: chord.map(|c| c.mods).unwrap_or(Mods::NONE),
            vk: chord.map(|c| c.vk),
            enabled: h.is_none_or(|h| h.enabled),
            kind,
            name: input(
                window,
                cx,
                h.map(|h| h.name.as_str()).unwrap_or(""),
                // The name the list shows when none is given (DESIGN.md).
                &h.map(|h| h.action.default_name())
                    .unwrap_or_else(|| "Optional".into()),
            ),
            path: input(window, cx, &path, "C:\\Program Files\\…\\app.exe"),
            args: input(window, cx, &args, "--new-window"),
            start_in: input(window, cx, &start_in, "The app's own folder"),
            url: input(window, cx, &url, "https://"),
            command: input(
                window,
                cx,
                &command,
                "powershell -File C:\\scripts\\backup.ps1",
            ),
            text: text_state,
            only_in: input(
                window,
                cx,
                &h.map(|h| h.only_in.join(", ")).unwrap_or_default(),
                "Every app (or e.g. chrome.exe)",
            ),
            kind_select,
            key_select,
            show,
            if_running,
            admin,
            hidden,
            method,
            op,
            place,
            custom,
            media,
            advanced: h.is_some_and(|h| !h.only_in.is_empty())
                || admin
                || !args.is_empty()
                || place.is_some(),
            confirm_delete: false,
            capturing: false,
            recorder: cx.focus_handle(),
        }
    }

    pub fn chord(&self) -> Option<Chord> {
        self.vk.map(|vk| Chord::new(self.mods, vk))
    }

    fn value(e: &Entity<InputState>, cx: &gpui::App) -> String {
        e.read(cx).value().trim().to_string()
    }

    /// The hotkey as the dialog stands, or why it can't be saved yet.
    pub fn build(&self, id: String, cx: &gpui::App) -> Result<Hotkey, String> {
        let keys = self.chord().ok_or("Choose the keys first.")?;
        let v = |e: &Entity<InputState>| Self::value(e, cx);
        let need = |s: String, what: &str| {
            if s.is_empty() {
                Err(format!("Fill in the {what}."))
            } else {
                Ok(s)
            }
        };
        let action = match self.kind {
            ActionKind::Launch => Action::Launch {
                path: need(v(&self.path), "application")?,
                args: v(&self.args),
                start_in: v(&self.start_in),
                show: self.show,
                if_running: self.if_running,
                admin: self.admin,
                place: self.place,
                custom: if self.place == Some(WindowOp::Custom) {
                    self.custom
                } else {
                    None
                },
            },
            ActionKind::OpenFile => Action::OpenFile {
                path: need(v(&self.path), "document")?,
            },
            ActionKind::OpenFolder => Action::OpenFolder {
                path: need(v(&self.path), "folder")?,
            },
            ActionKind::OpenUrl => Action::OpenUrl {
                url: need(v(&self.url), "web address")?,
            },
            ActionKind::TypeText => Action::TypeText {
                text: {
                    let t = self.text.read(cx).value().to_string();
                    if t.is_empty() {
                        return Err("Fill in the text to type.".into());
                    } else {
                        t
                    }
                },
                method: self.method,
            },
            ActionKind::Window => {
                if self.op == WindowOp::Custom && self.custom.is_none() {
                    return Err("Capture a window first, or pick another position.".into());
                }
                Action::Window {
                    op: self.op,
                    custom: if self.op == WindowOp::Custom {
                        self.custom
                    } else {
                        None
                    },
                }
            }
            ActionKind::Run => Action::Run {
                command: need(v(&self.command), "command")?,
                hidden: self.hidden,
            },
            ActionKind::Media => Action::Media { op: self.media },
            ActionKind::Desktop => Action::Desktop,
        };
        let only_in = v(&self.only_in)
            .split([',', ';'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Ok(Hotkey {
            id,
            keys,
            name: v(&self.name),
            enabled: self.enabled,
            only_in,
            action,
        })
    }
}

/// A small screen with the window's spot filled in (the position tiles).
fn screen(op: WindowOp, custom: Option<&CustomRect>, p: &Palette, on: bool) -> AnyElement {
    let (w, h) = (44.0f32, 28.0f32);
    let fill = if on { p.accent } else { p.muted };
    let rect = |x: f32, y: f32, rw: f32, rh: f32| {
        div()
            .absolute()
            .left(px(2. + x * (w - 4.)))
            .top(px(2. + y * (h - 4.)))
            .w(px((rw * (w - 4.)).max(2.)))
            .h(px((rh * (h - 4.)).max(2.)))
            .rounded(px(1.5))
            .bg(fill)
    };
    let frame = div()
        .relative()
        .w(px(w))
        .h(px(h))
        .rounded(px(3.))
        .border_1()
        .border_color(p.faint)
        .bg(p.bg);
    let inner = match op {
        WindowOp::Maximize => Some(rect(0., 0., 1., 1.)),
        WindowOp::Left => Some(rect(0., 0., 0.5, 1.)),
        WindowOp::Right => Some(rect(0.5, 0., 0.5, 1.)),
        WindowOp::Top => Some(rect(0., 0., 1., 0.5)),
        WindowOp::Bottom => Some(rect(0., 0.5, 1., 0.5)),
        WindowOp::TopLeft => Some(rect(0., 0., 0.5, 0.5)),
        WindowOp::TopRight => Some(rect(0.5, 0., 0.5, 0.5)),
        WindowOp::BottomLeft => Some(rect(0., 0.5, 0.5, 0.5)),
        WindowOp::BottomRight => Some(rect(0.5, 0.5, 0.5, 0.5)),
        WindowOp::Center => Some(rect(0.2, 0.15, 0.6, 0.7)),
        WindowOp::Restore => Some(rect(0.12, 0.14, 0.55, 0.6)),
        WindowOp::ToggleMaximize => Some(rect(0., 0., 1., 1.).opacity(0.5)),
        WindowOp::Minimize => Some(rect(0.36, 0.85, 0.28, 0.1)),
        WindowOp::OnTop => Some(rect(0.35, 0.05, 0.5, 0.6)),
        WindowOp::Close => Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(fill)
                .text_size(px(13.))
                .child("✕"),
        ),
        WindowOp::NextMonitor => Some(rect(0.55, 0.2, 0.4, 0.6)),
        WindowOp::Custom => Some(match custom {
            Some(c) => rect(
                (c.x as f32 / 1920.).clamp(0., 0.9),
                (c.y as f32 / 1080.).clamp(0., 0.9),
                (c.w as f32 / 1920.).clamp(0.05, 1.),
                (c.h as f32 / 1080.).clamp(0.05, 1.),
            ),
            None => div()
                .absolute()
                .inset(px(5.))
                .rounded(px(1.5))
                .border_1()
                .border_color(p.faint),
        }),
    };
    frame.children(inner).into_any_element()
}

/// A click listener that changes one thing in the open editor.
fn pick(
    cx: &mut Context<SettingsApp>,
    f: fn(&mut Editor),
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(
        move |this: &mut SettingsApp,
              _: &gpui::ClickEvent,
              _: &mut Window,
              cx: &mut Context<SettingsApp>| {
            if let Some(ed) = this.editor.as_mut() {
                f(ed);
            }
            cx.notify();
        },
    )
}

fn label(text: &'static str, p: &Palette) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted)
        .child(text)
}

impl SettingsApp {
    pub fn save_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self.editor.as_ref() else {
            return;
        };
        let verdict = conflict::check(ed.chord(), &[], &self.cfg, ed.original_id.as_deref());
        if !verdict.can_save() {
            let msg = verdict.message();
            self.show_toast(msg, None, cx);
            return;
        }
        let id = ed.original_id.clone().unwrap_or_default();
        let built = ed.build(id, cx);
        match built {
            Err(e) => self.show_toast(e, None, cx),
            Ok(mut h) => {
                let keys = h.keys.to_string().replace('+', " + ");
                match self
                    .cfg
                    .hotkeys
                    .iter()
                    .position(|x| Some(&x.id) == ed.original_id.as_ref())
                {
                    Some(i) => self.cfg.hotkeys[i] = h.clone(),
                    None => {
                        h.id = self.cfg.new_id(&h.display_name());
                        self.cfg.hotkeys.push(h.clone());
                    }
                }
                self.selected = Some(h.id.clone());
                self.save(cx);
                self.close_overlay(window, cx);
                self.show_toast(format!("Saved. {keys} is ready."), None, cx);
            }
        }
    }

    fn browse(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    if let Some(ed) = this.editor.as_ref() {
                        let s = p.display().to_string();
                        ed.path.update(cx, |st, cx| st.set_value(s, window, cx));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn capture(&mut self, cx: &mut Context<Self>) {
        if let Some(ed) = self.editor.as_mut() {
            ed.capturing = true;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async { win::rkey(&["capture", "--json"]) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let got = r
                    .ok()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim()).ok())
                    .and_then(|v| {
                        Some(CustomRect {
                            x: v.get("x")?.as_i64()? as i32,
                            y: v.get("y")?.as_i64()? as i32,
                            w: v.get("w")?.as_i64()? as i32,
                            h: v.get("h")?.as_i64()? as i32,
                            dpi: v.get("dpi")?.as_u64()? as u32,
                        })
                    });
                if let Some(ed) = this.editor.as_mut() {
                    ed.capturing = false;
                    if got.is_some() {
                        ed.custom = got;
                    }
                }
                if got.is_none() {
                    this.show_toast(
                        "No window was captured. Try again and click the window within 20 seconds.",
                        None,
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_editor(
        &mut self,
        p: &Palette,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ed = self.editor.as_ref().expect("editor is open");
        let chord = ed.chord();
        let verdict = self.live_verdict(chord, ed.original_id.as_deref());
        let vcolor = match verdict.level() {
            Level::Ok => p.ok,
            Level::Warn => p.warn,
            Level::Bad => p.bad,
            Level::None => p.faint,
        };
        let recording = ed.recorder.is_focused(_window);
        let mods = ed.mods;
        let modbox = |m: Mods, name: &'static str, cx: &mut Context<Self>| {
            Checkbox::new(SharedString::from(format!("mod-{name}")))
                .label(name)
                .checked(mods.contains(m))
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    if let Some(ed) = this.editor.as_mut() {
                        ed.mods.set(m, *on);
                    }
                    cx.notify();
                }))
        };

        let recorder = div()
            .id("recorder")
            .track_focus(&ed.recorder)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let k = e.keystroke.key.as_str();
                if matches!(
                    k,
                    "shift" | "control" | "alt" | "platform" | "function" | "win" | "super"
                ) {
                    return;
                }
                if k == "escape" && !e.keystroke.modifiers.modified() {
                    window.focus(&this.overlay_focus);
                    cx.notify();
                    return;
                }
                if k == "tab" && !e.keystroke.modifiers.control && !e.keystroke.modifiers.alt {
                    return;
                }
                if let (Some(vk), Some(ed)) = (key_from_name(k), this.editor.as_mut()) {
                    let m = e.keystroke.modifiers;
                    let mut mods = Mods::NONE;
                    mods.set(Mods::WIN, m.platform || ed.mods.contains(Mods::WIN));
                    mods.set(Mods::CTRL, m.control);
                    mods.set(Mods::ALT, m.alt);
                    mods.set(Mods::SHIFT, m.shift);
                    ed.mods = mods;
                    ed.vk = Some(vk);
                    let names = key_names();
                    if let Some(i) = names.iter().position(|n| key_from_name(n) == Some(vk)) {
                        ed.key_select.update(cx, |s, cx| {
                            s.set_selected_index(Some(IndexPath::default().row(i)), window, cx)
                        });
                    }
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_click(cx.listener(|this, _, window, cx| {
                if let Some(ed) = this.editor.as_ref() {
                    window.focus(&ed.recorder);
                }
                cx.notify();
            }))
            .h(px(60.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .border_1()
            .border_color(if recording { p.accent } else { p.keycap_line })
            .bg(p.bg)
            .cursor_pointer()
            .child(match chord {
                Some(c) => keycaps(&c, p, false).into_any_element(),
                None => div()
                    .text_color(p.faint)
                    .child(if recording {
                        "Press the keys"
                    } else {
                        "Click here and press the keys"
                    })
                    .into_any_element(),
            });

        let kind = ed.kind;
        let fields: AnyElement = match kind {
            ActionKind::Launch | ActionKind::OpenFile | ActionKind::OpenFolder => {
                let folder = kind == ActionKind::OpenFolder;
                v_flex()
                    .gap_1()
                    .child(label(
                        match kind {
                            ActionKind::Launch => "Application",
                            ActionKind::OpenFile => "Document",
                            _ => "Folder",
                        },
                        p,
                    ))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&ed.path).small()))
                            .child(
                                Button::new("browse")
                                    .small()
                                    .outline()
                                    .label("Browse…")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.browse(folder, window, cx)
                                    })),
                            ),
                    )
                    .into_any_element()
            }
            ActionKind::OpenUrl => v_flex()
                .gap_1()
                .child(label("Web address", p))
                .child(Input::new(&ed.url).small())
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.faint)
                        .child("Opens in your default browser."),
                )
                .into_any_element(),
            ActionKind::TypeText => {
                let method = ed.method;
                v_flex()
                    .gap_2()
                    .child(label("Text to type", p))
                    .child(Input::new(&ed.text))
                    .child(h_flex().gap_1().children(PLACEHOLDERS.iter().map(|ph| {
                        let ph = *ph;
                        Button::new(SharedString::from(format!("ph-{ph}")))
                            .xsmall()
                            .outline()
                            .label(ph)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(ed) = this.editor.as_ref() {
                                    ed.text.update(cx, |s, cx| {
                                        let v = format!("{}{ph}", s.value());
                                        s.set_value(v, window, cx);
                                    });
                                }
                            }))
                    })))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                choice(
                                    Button::new("m-keys").small(),
                                    method == TypeMethod::Keys,
                                    p,
                                    cx,
                                )
                                .label("Type it key by key")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if let Some(ed) = this.editor.as_mut() {
                                            ed.method = TypeMethod::Keys;
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                choice(
                                    Button::new("m-paste").small(),
                                    method == TypeMethod::Paste,
                                    p,
                                    cx,
                                )
                                .label("Paste it (works with emoji)")
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if let Some(ed) = this.editor.as_mut() {
                                            ed.method = TypeMethod::Paste;
                                        }
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .into_any_element()
            }
            ActionKind::Window => {
                let cur = ed.op;
                let custom = ed.custom;
                v_flex()
                    .gap_2()
                    .child(label("Make the current window", p))
                    .child(div().grid().grid_cols(4).gap(px(6.)).children(
                        WindowOp::ALL.iter().map(|op| {
                            let op = *op;
                            let on = cur == op;
                            v_flex()
                                .id(SharedString::from(format!("op-{op:?}")))
                                .items_center()
                                .gap(px(5.))
                                .py(px(8.))
                                .px(px(4.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(if on { p.accent } else { p.line })
                                .when(on, |d| d.bg(p.sel))
                                .hover(|s| s.bg(p.hover))
                                .cursor_pointer()
                                .text_size(px(11.))
                                .text_color(if on { p.text } else { p.muted })
                                .child(screen(op, custom.as_ref(), p, on))
                                .child(op.short())
                                .tooltip(move |window, cx| {
                                    gpui_component::tooltip::Tooltip::new(op.label())
                                        .build(window, cx)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(ed) = this.editor.as_mut() {
                                        ed.op = op;
                                    }
                                    cx.notify();
                                }))
                        }),
                    ))
                    .when(cur == WindowOp::Custom, |d| {
                        d.child(self.render_capture(p, cx))
                    })
                    .into_any_element()
            }
            ActionKind::Run => {
                let hidden = ed.hidden;
                v_flex()
                    .gap_2()
                    .child(label("Command", p))
                    .child(Input::new(&ed.command).small())
                    .child(
                        Checkbox::new("hidden")
                            .label("Run without a window")
                            .checked(hidden)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                if let Some(ed) = this.editor.as_mut() {
                                    ed.hidden = *on;
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
            ActionKind::Media => {
                let cur = ed.media;
                v_flex()
                    .gap_2()
                    .child(label("Do this", p))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_1()
                            .children(MediaOp::ALL.iter().map(|m| {
                                let m = *m;
                                choice(
                                    Button::new(SharedString::from(format!("media-{m:?}"))).small(),
                                    cur == m,
                                    p,
                                    cx,
                                )
                                .label(m.label())
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if let Some(ed) = this.editor.as_mut() {
                                            ed.media = m;
                                        }
                                        cx.notify();
                                    },
                                ))
                            })),
                    )
                    .into_any_element()
            }
            ActionKind::Desktop => div()
                .text_size(px(12.))
                .text_color(p.faint)
                .child("Hides every window, and brings them back on the next press. Same as Win+D.")
                .into_any_element(),
        };

        let advanced = ed.advanced;
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(label("Description", p))
                    .child(Input::new(&ed.name).small()),
            )
            .child(div().h(px(1.)).bg(p.line))
            .child(
                v_flex()
                    .gap_2()
                    .child(label("When I press these keys", p))
                    .child(recorder)
                    .child(
                        h_flex()
                            .gap_3()
                            .flex_wrap()
                            .child(modbox(Mods::ALT, "Alt", cx))
                            .child(modbox(Mods::CTRL, "Ctrl", cx))
                            .child(modbox(Mods::SHIFT, "Shift", cx))
                            .child(modbox(Mods::WIN, "Windows", cx))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .child("along with"),
                                    )
                                    .child(div().w(px(130.)).child(
                                        Select::new(&ed.key_select).small().placeholder("Key"),
                                    )),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_start()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(vcolor)
                            .when(verdict.level() == Level::Ok, |d| {
                                d.child(
                                    gpui_component::Icon::new(IconName::Check)
                                        .xsmall()
                                        .mt(px(3.)),
                                )
                            })
                            .when(matches!(verdict.level(), Level::Warn | Level::Bad), |d| {
                                d.child(
                                    gpui_component::Icon::new(IconName::TriangleAlert)
                                        .xsmall()
                                        .mt(px(3.)),
                                )
                            })
                            .child(div().flex_1().min_w_0().child(verdict.message())),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label("I want rKey to", p))
                    .child(Select::new(&ed.kind_select).small()),
            )
            .child(fields)
            .child(div().h(px(1.)).bg(p.line))
            .child(
                h_flex()
                    .id("advanced-toggle")
                    .gap_1()
                    .cursor_pointer()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .hover(|s| s.text_color(p.text))
                    .child(
                        gpui_component::Icon::new(if advanced {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .xsmall(),
                    )
                    .child("Advanced")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(ed) = this.editor.as_mut() {
                            ed.advanced = !ed.advanced;
                        }
                        cx.notify();
                    })),
            )
            .when(advanced, |d| d.child(self.render_advanced(p, cx)))
            .when(
                self.editor.as_ref().is_some_and(|e| e.confirm_delete),
                |d| {
                    let name = self
                        .editor
                        .as_ref()
                        .and_then(|e| e.original_id.as_ref())
                        .and_then(|id| self.cfg.get(id))
                        .map(|h| h.display_name())
                        .unwrap_or_default();
                    d.child(
                        h_flex()
                            .gap_2()
                            .p_3()
                            .rounded(px(8.))
                            .bg(p.bad.opacity(0.08))
                            .border_1()
                            .border_color(p.bad.opacity(0.35))
                            .child(
                                div()
                                    .flex_1()
                                    .child(format!("Remove {name}? You can undo this.")),
                            )
                            .child(
                                Button::new("keep")
                                    .small()
                                    .ghost()
                                    .label("Keep it")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(ed) = this.editor.as_mut() {
                                            ed.confirm_delete = false;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("remove-yes")
                                    .small()
                                    .danger()
                                    .label("Remove")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let i = this
                                            .editor
                                            .as_ref()
                                            .and_then(|e| e.original_id.clone())
                                            .and_then(|id| {
                                                this.cfg.hotkeys.iter().position(|h| h.id == id)
                                            });
                                        if let Some(i) = i {
                                            this.remove(i, cx);
                                        }
                                    })),
                            ),
                    )
                },
            )
    }

    fn render_capture(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ed = self.editor.as_ref().expect("editor is open");
        let custom = ed.custom;
        let capturing = ed.capturing;
        v_flex()
            .gap_2()
            .p_3()
            .rounded(px(8.))
            .bg(p.panel)
            .border_1()
            .border_color(p.line)
            .child(match custom {
                Some(c) => h_flex()
                    .gap_3()
                    .child(screen(WindowOp::Custom, Some(&c), p, true))
                    .child(
                        div()
                            .font_family("Cascadia Mono")
                            .text_size(px(12.))
                            .child(format!("{}, {} at {} × {} px", c.x, c.y, c.w, c.h)),
                    )
                    .into_any_element(),
                None => div().text_size(px(12.)).text_color(p.faint).child("No position captured yet.").into_any_element(),
            })
            .child(
                h_flex().child(
                    Button::new("capture")
                        .small()
                        .outline()
                        .loading(capturing)
                        .label(if capturing {
                            "Click the window you want…"
                        } else if custom.is_some() {
                            "Capture again"
                        } else {
                            "Capture from a window"
                        })
                        .disabled(capturing)
                        .on_click(cx.listener(|this, _, _, cx| this.capture(cx))),
                ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(p.faint)
                    .child("Click Capture, then click the window you want. rKey records where it is and how big it is, and adjusts for each monitor's scaling."),
            )
    }

    fn render_advanced(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ed = self.editor.as_ref().expect("editor is open");
        let launch = ed.kind == ActionKind::Launch;
        let (show, ir, admin, place, custom) =
            (ed.show, ed.if_running, ed.admin, ed.place, ed.custom);
        v_flex()
            .gap_3()
            .when(launch, |d| {
                d.child(v_flex().gap_1().child(label("Parameters", p)).child(Input::new(&ed.args).small()))
                    .child(v_flex().gap_1().child(label("Start in this folder", p)).child(Input::new(&ed.start_in).small()))
                    .child(
                        v_flex().gap_1().child(label("Display the window", p)).child(
                            h_flex()
                                .gap_1()
                                .child(choice(Button::new("sh-n").small(), show == Show::Normal, p, cx).label("Normal").on_click(pick(cx, |e| e.show = Show::Normal)))
                                .child(choice(Button::new("sh-min").small(), show == Show::Minimized, p, cx).label("Minimized").on_click(pick(cx, |e| e.show = Show::Minimized)))
                                .child(choice(Button::new("sh-max").small(), show == Show::Maximized, p, cx).label("Maximized").on_click(pick(cx, |e| e.show = Show::Maximized))),
                        ),
                    )
                    .child(
                        v_flex().gap_1().child(label("If it's already open", p)).child(
                            h_flex()
                                .gap_1()
                                .child(choice(Button::new("ir-s").small(), ir == IfRunning::Switch, p, cx).label("Switch to it").on_click(pick(cx, |e| e.if_running = IfRunning::Switch)))
                                .child(choice(Button::new("ir-n").small(), ir == IfRunning::New, p, cx).label("Open another").on_click(pick(cx, |e| e.if_running = IfRunning::New))),
                        ),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child(label("Place the window", p))
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(3)
                                    .gap(px(6.))
                                    .children(std::iter::once(None).chain(WindowOp::PLACES.iter().map(|o| Some(*o))).map(|o| {
                                        let on = place == o;
                                        v_flex()
                                            .id(SharedString::from(format!("pl-{o:?}")))
                                            .items_center()
                                            .gap(px(5.))
                                            .py(px(8.))
                                            .rounded(px(6.))
                                            .border_1()
                                            .border_color(if on { p.accent } else { p.line })
                                            .when(on, |d| d.bg(p.sel))
                                            .hover(|s| s.bg(p.hover))
                                            .cursor_pointer()
                                            .text_size(px(11.))
                                            .text_color(if on { p.text } else { p.muted })
                                            .child(screen(o.unwrap_or(WindowOp::Custom), if o.is_none() { None } else { custom.as_ref() }, p, on))
                                            .child(match o {
                                                None => "Where it opens",
                                                Some(op) => op.short(),
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(ed) = this.editor.as_mut() {
                                                    ed.place = o;
                                                }
                                                cx.notify();
                                            }))
                                    })),
                            )
                            .when(place == Some(WindowOp::Custom), |d| d.child(self.render_capture(p, cx))),
                    )
                    .child(Checkbox::new("admin").label("Run as administrator").checked(admin).on_click(cx.listener(
                        |this, on: &bool, _, cx| {
                            if let Some(ed) = this.editor.as_mut() {
                                ed.admin = *on;
                            }
                            cx.notify();
                        },
                    )))
            })
            .child(
                v_flex()
                    .gap_1()
                    .child(label("Only in this app", p))
                    .child(Input::new(&ed.only_in).small())
                    .child(div().text_size(px(12.)).text_color(p.faint).child(
                        "Leave empty to use it everywhere. Elsewhere, the keys do what they normally do.",
                    )),
            )
            .w(relative(1.))
    }

    pub fn render_editor_footer(&self, _p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ed = self.editor.as_ref().expect("editor is open");
        let existing = ed.original_id.clone();
        h_flex()
            .gap_2()
            .when(existing.is_some(), |d| {
                d.child(Button::new("remove").small().ghost().icon(own_icon("trash")).label("Remove").on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Some(ed) = this.editor.as_mut() {
                            ed.confirm_delete = true;
                        }
                        cx.notify();
                    },
                )))
            })
            .child(div().flex_1())
            .when_some(existing, |d, id| {
                d.child(
                    Button::new("try")
                        .small()
                        .ghost()
                        .icon(own_icon("play"))
                        .label("Try it")
                        .tooltip("Runs the saved version now")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !win::send_to_daemon(&format!("run:{id}")) {
                                this.show_toast("rKey isn't running, so nothing ran. Start it from the pill at the top.", None, cx);
                            }
                        })),
                )
            })
            .child(Button::new("cancel").small().outline().label("Cancel").on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx))))
            .child(Button::new("save").small().primary().label("Save").tooltip("Save (Ctrl+S)").on_click(cx.listener(|this, _, window, cx| this.save_editor(window, cx))))
    }
}
