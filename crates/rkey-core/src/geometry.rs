// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a window goes for each position: pure maths on rectangles, so the
//! daemon only has to read the monitor and call `SetWindowPos`.

use crate::config::{CustomRect, WindowOp};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }
    pub const fn xywh(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }
    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn center(&self) -> (i32, i32) {
        (self.left + self.width() / 2, self.top + self.height() / 2)
    }
    pub fn contains_point(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

fn scale(v: i32, to_dpi: u32, from_dpi: u32) -> i32 {
    if from_dpi == 0 || from_dpi == to_dpi {
        return v;
    }
    ((v as i64 * to_dpi as i64 + from_dpi as i64 / 2) / from_dpi as i64) as i32
}

/// The rectangle a window should take inside `work` (its monitor's work area,
/// the screen minus the taskbar). `current` is where it is now; `dpi` is the
/// monitor's. Returns `None` for operations that don't move the window.
pub fn target_rect(
    op: WindowOp,
    work: Rect,
    current: Rect,
    custom: Option<&CustomRect>,
    dpi: u32,
) -> Option<Rect> {
    let (w, h) = (work.width(), work.height());
    let (hw, hh) = (w / 2, h / 2);
    let r = match op {
        WindowOp::Maximize => work,
        WindowOp::Left => Rect::xywh(work.left, work.top, hw, h),
        WindowOp::Right => Rect::xywh(work.left + hw, work.top, w - hw, h),
        WindowOp::Top => Rect::xywh(work.left, work.top, w, hh),
        WindowOp::Bottom => Rect::xywh(work.left, work.top + hh, w, h - hh),
        WindowOp::TopLeft => Rect::xywh(work.left, work.top, hw, hh),
        WindowOp::TopRight => Rect::xywh(work.left + hw, work.top, w - hw, hh),
        WindowOp::BottomLeft => Rect::xywh(work.left, work.top + hh, hw, h - hh),
        WindowOp::BottomRight => Rect::xywh(work.left + hw, work.top + hh, w - hw, h - hh),
        WindowOp::Center => {
            let cw = current.width().min(w);
            let ch = current.height().min(h);
            Rect::xywh(work.left + (w - cw) / 2, work.top + (h - ch) / 2, cw, ch)
        }
        WindowOp::Custom => {
            let c = custom?;
            let x = scale(c.x, dpi, c.dpi);
            let y = scale(c.y, dpi, c.dpi);
            let cw = scale(c.w, dpi, c.dpi).min(w).max(1);
            let ch = scale(c.h, dpi, c.dpi).min(h).max(1);
            // Keep it on the screen if this monitor is smaller.
            let x = x.clamp(0, (w - cw).max(0));
            let y = y.clamp(0, (h - ch).max(0));
            Rect::xywh(work.left + x, work.top + y, cw, ch)
        }
        _ => return None,
    };
    Some(r)
}

/// Moves a window from one monitor to another, keeping its place and size in
/// proportion to the work areas.
pub fn move_to_monitor(current: Rect, from: Rect, to: Rect) -> Rect {
    let fx = |v: i32| v as i64;
    let (fw, fh) = (fx(from.width()).max(1), fx(from.height()).max(1));
    let (tw, th) = (fx(to.width()), fx(to.height()));
    let x = to.left as i64 + (fx(current.left - from.left) * tw) / fw;
    let y = to.top as i64 + (fx(current.top - from.top) * th) / fh;
    let w = (fx(current.width()) * tw / fw).min(tw);
    let h = (fx(current.height()) * th / fh).min(th);
    Rect::xywh(x as i32, y as i32, w as i32, h as i32)
}

/// The monitor after `current` in a list ordered left to right, wrapping.
pub fn next_monitor(monitors: &[Rect], current: usize) -> usize {
    if monitors.is_empty() {
        0
    } else {
        (current + 1) % monitors.len()
    }
}

/// Records a window's position on its monitor, for a custom position.
pub fn capture(window: Rect, work: Rect, dpi: u32) -> CustomRect {
    CustomRect {
        x: window.left - work.left,
        y: window.top - work.top,
        w: window.width(),
        h: window.height(),
        dpi,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect::new(0, 0, 1920, 1040);

    #[test]
    fn halves_and_quarters_fill_the_work_area() {
        let cur = Rect::xywh(100, 100, 800, 600);
        assert_eq!(
            target_rect(WindowOp::Left, WORK, cur, None, 96),
            Some(Rect::new(0, 0, 960, 1040))
        );
        assert_eq!(
            target_rect(WindowOp::Right, WORK, cur, None, 96),
            Some(Rect::new(960, 0, 1920, 1040))
        );
        assert_eq!(
            target_rect(WindowOp::BottomRight, WORK, cur, None, 96),
            Some(Rect::new(960, 520, 1920, 1040))
        );
        assert_eq!(
            target_rect(WindowOp::Maximize, WORK, cur, None, 96),
            Some(WORK)
        );
        assert_eq!(target_rect(WindowOp::Minimize, WORK, cur, None, 96), None);
    }

    #[test]
    fn odd_sizes_leave_no_gap() {
        let work = Rect::new(-1281, 0, 0, 1023);
        let l = target_rect(WindowOp::Left, work, work, None, 96).unwrap();
        let r = target_rect(WindowOp::Right, work, work, None, 96).unwrap();
        assert_eq!(l.right, r.left);
        assert_eq!(r.right, work.right);
    }

    #[test]
    fn center_keeps_the_size_and_fits() {
        let c = target_rect(WindowOp::Center, WORK, Rect::xywh(0, 0, 800, 600), None, 96).unwrap();
        assert_eq!(c, Rect::xywh(560, 220, 800, 600));
        let big = target_rect(
            WindowOp::Center,
            WORK,
            Rect::xywh(0, 0, 3000, 2000),
            None,
            96,
        )
        .unwrap();
        assert_eq!(big, WORK);
    }

    #[test]
    fn custom_scales_with_dpi_and_stays_on_screen() {
        let custom = CustomRect {
            x: 1440,
            y: 0,
            w: 480,
            h: 640,
            dpi: 96,
        };
        let same = target_rect(WindowOp::Custom, WORK, WORK, Some(&custom), 96).unwrap();
        assert_eq!(same, Rect::xywh(1440, 0, 480, 640));
        let work150 = Rect::new(0, 0, 2560, 1400);
        let scaled = target_rect(WindowOp::Custom, work150, WORK, Some(&custom), 144).unwrap();
        assert_eq!((scaled.width(), scaled.height()), (720, 960));
        assert_eq!(scaled.right, 2560, "clamped to the right edge");
        assert_eq!(target_rect(WindowOp::Custom, WORK, WORK, None, 96), None);
    }

    #[test]
    fn moving_between_monitors_keeps_proportions() {
        let left = Rect::new(0, 0, 1920, 1080);
        let right = Rect::new(1920, 0, 1920 + 2560, 1440);
        let moved = move_to_monitor(Rect::xywh(0, 0, 960, 540), left, right);
        assert_eq!(moved, Rect::xywh(1920, 0, 1280, 720));
        assert_eq!(next_monitor(&[left, right], 1), 0);
    }

    #[test]
    fn capture_is_relative_to_the_monitor() {
        let work = Rect::new(1920, 0, 3840, 1040);
        let c = capture(Rect::xywh(2000, 50, 400, 300), work, 120);
        assert_eq!(
            c,
            CustomRect {
                x: 80,
                y: 50,
                w: 400,
                h: 300,
                dpi: 120
            }
        );
    }
}
