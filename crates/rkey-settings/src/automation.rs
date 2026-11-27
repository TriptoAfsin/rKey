// SPDX-License-Identifier: GPL-3.0-or-later
//! The end-to-end automation channel (crates/rkey-e2e). Only in builds with
//! the `e2e` feature; release builds don't contain it, and CI checks that.
//!
//! A localhost socket takes one JSON request per line and answers one JSON
//! line: drive the real window (new hotkey, set keys, pick an action, save,
//! toggle, remove, undo, switch view or theme) and read its state back. Its
//! port is written to `e2e-port.txt` in the data folder.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use gpui::{Context, Window};
use rkey_core::config::{ActionKind, ThemeMode, WindowOp};
use serde_json::{Value, json};

use crate::app::SettingsApp;

type Request = (Value, Sender<Value>);

/// Starts the socket and the loop that runs its requests on the UI thread.
pub fn start(dir: &std::path::Path, window: &mut Window, cx: &mut Context<SettingsApp>) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(addr) = listener.local_addr() else {
        return;
    };
    let _ = std::fs::write(dir.join("e2e-port.txt"), addr.port().to_string());
    let (tx, rx): (Sender<Request>, Receiver<Request>) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut out = stream.try_clone().expect("socket clones");
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let req: Value = serde_json::from_str(&line).unwrap_or(json!({}));
                    let (rtx, rrx) = channel();
                    if tx.send((req, rtx)).is_err() {
                        return;
                    }
                    let reply = rrx
                        .recv_timeout(Duration::from_secs(10))
                        .unwrap_or(json!({"ok": false, "error": "timeout"}));
                    if writeln!(out, "{reply}").is_err() {
                        return;
                    }
                }
            });
        }
    });
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(25))
                .await;
            while let Ok((req, reply)) = rx.try_recv() {
                let r = this.update_in(cx, |this, window, cx| handle(this, &req, window, cx));
                let _ = reply.send(r.unwrap_or(json!({"ok": false, "error": "window closed"})));
            }
        }
    })
    .detach();
}

fn str_arg<'a>(req: &'a Value, key: &str) -> &'a str {
    req.get(key).and_then(Value::as_str).unwrap_or("")
}

fn handle(
    app: &mut SettingsApp,
    req: &Value,
    window: &mut Window,
    cx: &mut Context<SettingsApp>,
) -> Value {
    let ok = |extra: Value| {
        let mut v = json!({"ok": true});
        if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
            o.extend(e);
        }
        v
    };
    let err = |msg: &str| json!({"ok": false, "error": msg});
    match str_arg(req, "cmd") {
        "state" => ok(app.e2e_state(cx)),
        "new" => {
            let preset = str_arg(req, "keys").parse().ok();
            app.open_editor(None, preset, window, cx);
            ok(json!({}))
        }
        "edit" => match app
            .cfg
            .hotkeys
            .iter()
            .position(|h| h.id == str_arg(req, "id"))
        {
            Some(i) => {
                app.open_editor(Some(i), None, window, cx);
                ok(json!({}))
            }
            None => err("no such hotkey"),
        },
        "set_keys" => match (
            str_arg(req, "keys").parse::<rkey_core::Chord>(),
            app.editor.as_mut(),
        ) {
            (Ok(c), Some(ed)) => {
                ed.mods = c.mods;
                ed.vk = Some(c.vk);
                cx.notify();
                ok(json!({}))
            }
            (Err(e), _) => err(&e.to_string()),
            (_, None) => err("no editor open"),
        },
        "set_kind" => {
            let want = str_arg(req, "kind");
            match (
                ActionKind::ALL
                    .iter()
                    .find(|k| k.label() == want || k.short() == want),
                app.editor.as_mut(),
            ) {
                (Some(k), Some(ed)) => {
                    ed.kind = *k;
                    cx.notify();
                    ok(json!({}))
                }
                _ => err("unknown kind or no editor open"),
            }
        }
        "set_op" => match (
            serde_json::from_value::<WindowOp>(json!(str_arg(req, "op"))),
            app.editor.as_mut(),
        ) {
            (Ok(op), Some(ed)) => {
                ed.op = op;
                cx.notify();
                ok(json!({}))
            }
            _ => err("unknown op or no editor open"),
        },
        "set_text" => {
            let Some(ed) = app.editor.as_ref() else {
                return err("no editor open");
            };
            let field = match str_arg(req, "field") {
                "name" => ed.name.clone(),
                "path" => ed.path.clone(),
                "args" => ed.args.clone(),
                "start_in" => ed.start_in.clone(),
                "url" => ed.url.clone(),
                "command" => ed.command.clone(),
                "text" => ed.text.clone(),
                "only_in" => ed.only_in.clone(),
                _ => return err("unknown field"),
            };
            let value = str_arg(req, "value").to_string();
            field.update(cx, |s, cx| s.set_value(value, window, cx));
            ok(json!({}))
        }
        "save" => {
            app.save_editor(window, cx);
            ok(json!({"editor_open": app.dialog_open() && app.editor.is_some()}))
        }
        "cancel" | "close" => {
            app.close_overlay(window, cx);
            ok(json!({}))
        }
        "toggle" => match app
            .cfg
            .hotkeys
            .iter()
            .position(|h| h.id == str_arg(req, "id"))
        {
            Some(i) => {
                app.toggle(i, cx);
                ok(json!({}))
            }
            None => err("no such hotkey"),
        },
        "remove" => match app
            .cfg
            .hotkeys
            .iter()
            .position(|h| h.id == str_arg(req, "id"))
        {
            Some(i) => {
                app.remove(i, cx);
                ok(json!({}))
            }
            None => err("no such hotkey"),
        },
        // Remove as a person does: ask first, then confirm.
        "ask_remove" => match app
            .cfg
            .hotkeys
            .iter()
            .position(|h| h.id == str_arg(req, "id"))
        {
            Some(i) => {
                app.ask_remove(i, window, cx);
                ok(json!({}))
            }
            None => err("no such hotkey"),
        },
        "confirm_remove" => {
            app.confirm_remove_now(window, cx);
            ok(json!({}))
        }
        "undo" => {
            app.e2e_undo(cx);
            ok(json!({}))
        }
        "view" => {
            app.e2e_set_view(str_arg(req, "view") == "keyboard", cx);
            ok(json!({}))
        }
        "theme" => {
            let mode = match str_arg(req, "theme") {
                "light" => ThemeMode::Light,
                "dark" => ThemeMode::Dark,
                _ => ThemeMode::System,
            };
            app.cfg.settings.theme = mode;
            crate::theme::apply(&app.cfg.settings, window, cx);
            app.save(cx);
            ok(json!({}))
        }
        "settings" => {
            app.e2e_open_settings(window, cx);
            ok(json!({}))
        }
        "bounds" => {
            let b = window.bounds();
            ok(json!({
                "x": f32::from(b.origin.x), "y": f32::from(b.origin.y),
                "w": f32::from(b.size.width), "h": f32::from(b.size.height),
            }))
        }
        "quit" => {
            window.remove_window();
            ok(json!({}))
        }
        _ => err("unknown command"),
    }
}
