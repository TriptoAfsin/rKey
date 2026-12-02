// SPDX-License-Identifier: GPL-3.0-or-later
//! DESIGN.md's colour tokens, for both modes, laid over gpui-component's
//! theme so its inputs, buttons and switches match the rest of the window.

use gpui::{App, Global, Hsla, Window, WindowAppearance, rgb, rgba};
use gpui_component::scroll::ScrollbarShow;
use gpui_component::{Theme, ThemeMode};
use rkey_core::config::{Settings, ThemeMode as Mode};
use std::sync::atomic::{AtomicU32, Ordering};

/// Accent presets for Settings > Appearance: name and colour. "windows" uses
/// Windows' own accent.
pub const ACCENTS: [(&str, u32); 7] = [
    ("Cobalt", 0x2F5BEA),
    ("Violet", 0x7C5CFF),
    ("Rose", 0xE5487A),
    ("Amber", 0xE59400),
    ("Emerald", 0x1F9D63),
    ("Teal", 0x0EA5A4),
    ("Graphite", 0x5B6474),
];

// The interface size and text size, as thousandths, read while drawing.
static UI: AtomicU32 = AtomicU32::new(1000);
static TEXT: AtomicU32 = AtomicU32::new(1000);

fn ui() -> f32 {
    ui_scale()
}

/// Settings > Interface size, as a factor (1.0 = 100 %).
pub fn ui_scale() -> f32 {
    UI.load(Ordering::Relaxed) as f32 / 1000.0
}
fn text() -> f32 {
    TEXT.load(Ordering::Relaxed) as f32 / 1000.0
}

/// A length in the window, scaled by Settings > Interface size.
pub fn sz(v: f32) -> gpui::Pixels {
    gpui::px(v * ui())
}

/// A text size, scaled by Interface size and Text size.
pub fn ts(v: f32) -> gpui::Pixels {
    gpui::px(v * ui() * text())
}

/// "#RRGGBB" -> 0xRRGGBB.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().trim_start_matches('#');
    (h.len() == 6)
        .then(|| u32::from_str_radix(h, 16).ok())
        .flatten()
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // `dark` and `spark` are for the "just fired" flash, next.
pub struct Palette {
    pub dark: bool,
    pub bg: Hsla,
    pub panel: Hsla,
    pub raised: Hsla,
    pub hover: Hsla,
    /// Ghost and outline button hover, menu item hover: works on any surface.
    pub btn_hover: Hsla,
    /// Button pressed.
    pub btn_press: Hsla,
    /// Close caption button hover, and the glyph on it (Windows' own red).
    pub caption_close: Hsla,
    pub on_caption_close: Hsla,
    pub sel: Hsla,
    pub line: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub keycap: Hsla,
    pub keycap_edge: Hsla,
    pub keycap_line: Hsla,
    pub res: Hsla,
    pub res_ink: Hsla,
    pub spark: Hsla,
    pub ok: Hsla,
    pub warn: Hsla,
    pub bad: Hsla,
    pub scrim: Hsla,
}

impl Global for Palette {}

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}
fn hexa(c: u32) -> Hsla {
    rgba(c).into()
}

/// Windows' accent colour (`HKCU\Software\Microsoft\Windows\DWM\AccentColor`,
/// stored as 0xAABBGGRR), as 0xRRGGBB.
#[cfg(windows)]
pub fn windows_accent() -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let sub: Vec<u16> = "Software\\Microsoft\\Windows\\DWM\0"
        .encode_utf16()
        .collect();
    let val: Vec<u16> = "AccentColor\0".encode_utf16().collect();
    let mut out = 0u32;
    let mut size = 4u32;
    // SAFETY: out is a 4-byte buffer and size says so; strings are null-terminated.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut out as *mut u32 as *mut _,
            &mut size,
        )
    };
    (r == 0).then(|| {
        let (r, g, b) = (out & 0xFF, (out >> 8) & 0xFF, (out >> 16) & 0xFF);
        (r << 16) | (g << 8) | b
    })
}
#[cfg(not(windows))]
pub fn windows_accent() -> Option<u32> {
    None
}

/// Keeps the accent's hue and moves its lightness until it reads on the
/// background (DESIGN.md, "Accent").
fn fit_accent(c: Hsla, dark: bool) -> Hsla {
    let mut c = c;
    if dark {
        c.l = c.l.max(0.68);
    } else {
        c.l = c.l.min(0.48);
    }
    c.s = c.s.min(0.85);
    c
}

pub fn palette(dark: bool, accent_choice: &str) -> Palette {
    let chosen = if accent_choice == "windows" {
        windows_accent()
    } else {
        parse_hex(accent_choice)
    };
    let accent = chosen.map(|c| fit_accent(hex(c), dark));
    if dark {
        Palette {
            dark,
            bg: hex(0x121317),
            panel: hex(0x0E0F12),
            raised: hex(0x1C1E24),
            hover: hex(0x1A1C21),
            btn_hover: hexa(0xECEDF11A),
            btn_press: hexa(0xECEDF12E),
            caption_close: hex(0xC42B1C),
            on_caption_close: hex(0xFFFFFF),
            sel: hexa(0x7C9BFF29),
            line: hex(0x26282F),
            text: hex(0xECEDF1),
            muted: hex(0xA3A7B3),
            faint: hex(0x8D919D),
            accent: accent.unwrap_or(hex(0x7C9BFF)),
            on_accent: hex(0x0B1230),
            keycap: hex(0x24272F),
            keycap_edge: hex(0x0A0B0E),
            keycap_line: hex(0x363A44),
            res: hex(0x17191E),
            res_ink: hex(0x7F8491),
            spark: hex(0xFFB020),
            ok: hex(0x4CC38A),
            warn: hex(0xE6B450),
            bad: hex(0xF06A6A),
            scrim: hexa(0x0000008C),
        }
    } else {
        Palette {
            dark,
            bg: hex(0xFBFBFD),
            panel: hex(0xF3F4F8),
            raised: hex(0xFFFFFF),
            hover: hex(0xEEF0F5),
            btn_hover: hexa(0x15171C12),
            btn_press: hexa(0x15171C24),
            caption_close: hex(0xC42B1C),
            on_caption_close: hex(0xFFFFFF),
            sel: hexa(0x2F5BEA1A),
            line: hex(0xE3E5EC),
            text: hex(0x15171C),
            muted: hex(0x555B69),
            faint: hex(0x6B7180),
            accent: accent.unwrap_or(hex(0x2F5BEA)),
            on_accent: hex(0xFFFFFF),
            keycap: hex(0xFFFFFF),
            keycap_edge: hex(0xC9CED9),
            keycap_line: hex(0xD9DDE6),
            res: hex(0xECEEF3),
            res_ink: hex(0x6B7180),
            spark: hex(0xE59400),
            ok: hex(0x1F9D63),
            warn: hex(0xA86A0B),
            bad: hex(0xC9302C),
            scrim: hexa(0x14162052),
        }
    }
}

pub fn is_dark(mode: Mode, window: &Window) -> bool {
    match mode {
        Mode::Light => false,
        Mode::Dark => true,
        Mode::System => matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    }
}

/// Sets both gpui-component's theme and rKey's palette from the settings:
/// mode, accent, interface size and text size.
pub fn apply(settings: &Settings, window: &mut Window, cx: &mut App) {
    let dark = is_dark(settings.theme, window);
    let p = palette(dark, &settings.accent);
    UI.store(settings.ui_scale.clamp(80, 150) * 10, Ordering::Relaxed);
    TEXT.store(
        (settings.text_size.factor() * 1000.0) as u32,
        Ordering::Relaxed,
    );
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let t = Theme::global_mut(cx);
    t.font_family = "Segoe UI".into();
    t.font_size = ts(13.);
    t.mono_font_family = "Cascadia Mono".into();
    t.mono_font_size = ts(12.);
    t.radius = gpui::px(6.);
    t.radius_lg = gpui::px(8.);
    t.shadow = false;
    t.scrollbar_show = ScrollbarShow::Always;
    let c = &mut t.colors;
    c.background = p.bg;
    c.foreground = p.text;
    c.border = p.line;
    c.input = p.keycap_line;
    c.ring = p.accent;
    c.caret = p.accent;
    c.selection = p.accent.opacity(0.3);
    c.primary = p.accent;
    c.primary_hover = p.accent.opacity(0.9);
    c.primary_active = p.accent.opacity(0.8);
    c.primary_foreground = p.on_accent;
    c.secondary = p.raised;
    c.secondary_hover = p.btn_hover;
    c.secondary_active = p.btn_press;
    c.secondary_foreground = p.text;
    c.muted = p.panel;
    c.muted_foreground = p.muted;
    c.accent = p.btn_hover;
    c.accent_foreground = p.text;
    c.list = p.bg;
    c.list_hover = p.hover;
    c.list_active = p.sel;
    c.list_active_border = p.accent;
    c.popover = p.raised;
    c.popover_foreground = p.text;
    c.title_bar = p.panel;
    c.title_bar_border = p.panel;
    c.danger = p.bad;
    c.danger_hover = p.bad.opacity(0.9);
    c.danger_active = p.bad.opacity(0.8);
    c.danger_foreground = hex(0xFFFFFF);
    c.warning = p.warn;
    c.success = p.ok;
    c.overlay = p.scrim;
    c.switch = p.line;
    c.scrollbar_thumb = p.faint.opacity(0.5);
    c.scrollbar_thumb_hover = p.faint;
    c.window_border = p.line;
    c.link = p.accent;
    cx.set_global(p);
    window.refresh();
}

pub fn get(cx: &App) -> Palette {
    *cx.global::<Palette>()
}
