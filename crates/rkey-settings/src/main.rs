// SPDX-License-Identifier: GPL-3.0-or-later
//! `rkey-settings.exe`: the window you edit hotkeys in, drawn with GPUI.
//!
//! It runs only while it's open: it writes `config.toml`, the daemon
//! (`rkey.exe`) reloads it, and closing the window ends this process and
//! frees all its memory (AGENTS.md, "The one rule").

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod assets;
#[cfg(feature = "e2e")]
mod automation;
mod bounds;
mod editor;
mod theme;
#[cfg(windows)]
mod win;

use gpui::{AppContext, Application, WindowOptions, px, size};
use gpui_component::{Root, TitleBar};

fn main() {
    #[cfg(windows)]
    if !win::claim_single_instance() {
        return;
    }
    Application::new().with_assets(assets::Assets).run(|cx| {
        gpui_component::init(cx);
        app::bind_keys(cx);
        let dir = rkey_core::paths::current_data_dir();
        let mut titlebar = TitleBar::title_bar_options();
        titlebar.title = Some(win::WINDOW_TITLE.into());
        let options = WindowOptions {
            window_bounds: Some(bounds::restore(&dir, cx)),
            titlebar: Some(titlebar),
            window_min_size: Some(size(px(bounds::MIN_W), px(bounds::MIN_H))),
            app_id: Some("rKey".into()),
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            // Remember where the window was, for next time (bounds.rs).
            let save_dir = dir.clone();
            window.on_window_should_close(cx, move |window, _| {
                bounds::save(&save_dir, window.window_bounds());
                // The daemon says rKey is still running, in the tray (if the
                // user wants that notice and the daemon is up).
                win::send_to_daemon("window-closed");
                true
            });
            let view = cx.new(|cx| app::SettingsApp::new(dir.clone(), window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        });
        if opened.is_err() {
            cx.quit();
            return;
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
