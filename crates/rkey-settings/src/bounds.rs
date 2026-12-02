// SPDX-License-Identifier: GPL-3.0-or-later
//! Remembers where the window was (`window.json`): position, size and whether
//! it was maximized, on whichever monitor. If that monitor is gone, or the
//! title bar would be off screen, the window opens centred on the main one.

use std::path::Path;

use gpui::{App, Bounds, Pixels, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

const FILE: &str = "window.json";
pub const DEFAULT_W: f32 = 960.;
pub const DEFAULT_H: f32 = 600.;
pub const MIN_W: f32 = 640.;
pub const MIN_H: f32 = 420.;

#[derive(Serialize, Deserialize)]
struct Saved {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    maximized: bool,
}

pub fn save(dir: &Path, wb: WindowBounds) {
    let (b, maximized) = match wb {
        WindowBounds::Windowed(b) => (b, false),
        WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
    };
    let s = Saved {
        x: f32::from(b.origin.x),
        y: f32::from(b.origin.y),
        w: f32::from(b.size.width),
        h: f32::from(b.size.height),
        maximized,
    };
    if let Ok(json) = serde_json::to_string(&s) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(FILE), json);
    }
}

pub fn restore(dir: &Path, cx: &App) -> WindowBounds {
    let saved: Option<Saved> = std::fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    if let Some(s) = saved {
        let b = Bounds::new(
            point(px(s.x), px(s.y)),
            size(px(s.w.max(MIN_W)), px(s.h.max(MIN_H))),
        );
        // The title bar strip must land on a monitor that exists now.
        let strip: Bounds<Pixels> = Bounds::new(
            point(px(s.x + 48.), px(s.y)),
            size(px((s.w - 96.).max(64.)), px(32.)),
        );
        if cx.displays().iter().any(|d| d.bounds().intersects(&strip)) {
            return if s.maximized {
                WindowBounds::Maximized(b)
            } else {
                WindowBounds::Windowed(b)
            };
        }
    }
    WindowBounds::Windowed(Bounds::centered(
        None,
        size(px(DEFAULT_W), px(DEFAULT_H)),
        cx,
    ))
}

const COLUMNS_FILE: &str = "columns.json";
/// Default widths of the Hotkey, Name and Action columns (unscaled px).
pub const COL_DEFAULT: [f32; 3] = [210., 240., 150.];
/// The narrowest each of those columns may get.
pub const COL_MIN: [f32; 3] = [120., 90., 80.];

/// The list's column widths (`columns.json`), or the defaults.
pub fn load_columns(dir: &Path) -> [f32; 3] {
    let saved: Option<[f32; 3]> = std::fs::read_to_string(dir.join(COLUMNS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let mut cols = saved.unwrap_or(COL_DEFAULT);
    for (c, min) in cols.iter_mut().zip(COL_MIN) {
        if !c.is_finite() {
            *c = min;
        }
        *c = c.clamp(min, 640.);
    }
    cols
}

pub fn save_columns(dir: &Path, cols: [f32; 3]) {
    if let Ok(json) = serde_json::to_string(&cols) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(COLUMNS_FILE), json);
    }
}
