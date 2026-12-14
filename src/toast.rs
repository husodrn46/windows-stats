//! Notifications as a small card in the corner above the taskbar, drawn like the popups.
//! Self-drawn rather than a Windows toast: unpackaged apps need a registered app id and a Start
//! menu shortcut for those, and this works the same on every machine.
//!
//! A card has a tone icon (warning or information), a title, a short text and, when a click
//! leads somewhere, two buttons: the action ("Reliability Monitor", "Storage settings") and
//! Close. A click anywhere but Close runs the action, as before.

use crate::canvas::{Canvas, Color, FontSpec, FW_NORMAL, FW_SEMIBOLD};
use crate::util::{pcwstr, wide};
use crate::widgets::Theme;
use windows::Win32::Foundation::{HINSTANCE, HWND, POINT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::WindowsAndMessaging::*;

/// timer that hides the card
pub const TOAST_TIMER: usize = 9;
const SHOW_MS: u32 = 8000;
/// a card with buttons stays a little longer
const SHOW_ACTION_MS: u32 = 12000;
const W_DIP: f32 = 340.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// something happened (a threshold, a restart): amber
    Warning,
    /// news, a model session, an update: the accent colour
    Info,
}

pub struct Toast {
    pub hwnd: HWND,
    canvas: Canvas,
    pub visible: bool,
    /// the Close button, in card coordinates, when the card has buttons
    close: Option<(i32, i32, i32, i32)>,
}

impl Toast {
    pub fn new(hinstance: HINSTANCE, class: &str) -> Option<Self> {
        let cls = wide(class);
        let title = wide("Windows Stats notification");
        let hwnd = unsafe {
            CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, pcwstr(&cls), pcwstr(&title), WS_POPUP, 0, 0, 10, 10, None, None, hinstance, None).ok()?
        };
        Some(Self { hwnd, canvas: Canvas::new(), visible: false, close: None })
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                let _ = KillTimer(self.hwnd, TOAST_TIMER);
            }
            self.visible = false;
        }
    }

    /// The click at (x, y), card coordinates, is on the Close button.
    pub fn on_close(&self, x: i32, y: i32) -> bool {
        self.close.map_or(false, |(cx, cy, cw, ch)| x >= cx && x < cx + cw && y >= cy && y < cy + ch)
    }

    /// Show a card in the bottom-right corner of the primary monitor's work area. `action` is the
    /// label of the button that does what a click does; None: no buttons.
    pub fn show(&mut self, t: &Theme, light: bool, title: &str, body: &str, tone: Tone, action: Option<&str>) {
        let pad = t.s(14.0);
        let icon = t.s(26.0);
        let tf = FontSpec { px: t.s(13.5), weight: FW_SEMIBOLD, mono: false };
        let bf = FontSpec { px: t.s(12.0), weight: FW_NORMAL, mono: false };
        let x = pad + icon + t.s(10.0);
        // buttons: the action and Close side by side; a long translation widens the card
        let bpad = t.s(12.0);
        let close = crate::i18n::t("toast.close");
        let a_w = action.map(|l| self.canvas.measure_text(l, bf).0 + bpad * 2).unwrap_or(0);
        let c_w = self.canvas.measure_text(&close, bf).0 + bpad * 2;
        let gap = t.s(8.0);
        let mut w = t.s(W_DIP);
        if action.is_some() {
            w = w.max(x + a_w + gap + c_w + pad);
        }
        // word-wrap the body to the text column
        let max_w = w - x - pad;
        let mut lines: Vec<String> = Vec::new();
        for paragraph in body.split('\n').filter(|p| !p.is_empty()) {
            let mut line = String::new();
            for word in paragraph.split(' ') {
                let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if line.is_empty() || self.canvas.measure_text(&cand, bf).0 <= max_w {
                    line = cand;
                } else {
                    lines.push(std::mem::replace(&mut line, word.to_string()));
                }
            }
            lines.push(line);
        }
        let th = self.canvas.measure_text(title, tf).1;
        let lh = self.canvas.measure_text("X", bf).1;
        let btn_h = t.s(26.0);
        let buttons = action.map(|_| t.s(12.0) + btn_h).unwrap_or(0);
        let h = (pad * 2 + th + t.s(3.0) + lh * lines.len() as i32 + buttons).max(pad * 2 + icon);
        self.canvas.resize(w, h);
        self.canvas.clear();
        let r = t.s(8.0) as f32;
        let bg = if light { Color::rgba(0xF9, 0xF9, 0xF9, 250) } else { Color::rgba(0x2B, 0x2B, 0x2B, 250) };
        self.canvas.fill_round_rect(0, 0, w, h, r, bg);
        self.canvas.stroke_round_rect_r(0, 0, w, h, r, t.dim.alpha(0.35));
        // tone icon: a tinted circle with "!" or "i"
        let tone_c = match tone {
            Tone::Warning if light => Color::rgb(0xC2, 0x7A, 0x0E),
            Tone::Warning => Color::rgb(0xF0, 0xA3, 0x3A),
            Tone::Info => t.accent,
        };
        let (cx, cy, cr) = ((pad + icon / 2) as f32, (pad + icon / 2) as f32, icon as f32 / 2.0);
        self.canvas.fill_circle(cx, cy, cr, tone_c.alpha(0.18));
        let glyph = if tone == Tone::Warning { "!" } else { "i" };
        let gf = FontSpec { px: t.s(14.0), weight: FW_SEMIBOLD, mono: false };
        let (gw, gh) = self.canvas.measure_text(glyph, gf);
        self.canvas.draw_text(glyph, (cx - gw as f32 / 2.0).round() as i32, (cy - gh as f32 / 2.0).round() as i32, gf, tone_c);
        // title and text
        self.canvas.draw_text(title, x, pad, tf, t.text);
        let mut y = pad + th + t.s(3.0);
        let body_c = if light { t.text.alpha(0.78) } else { t.text.alpha(0.80) };
        for l in &lines {
            self.canvas.draw_text(l, x, y, bf, body_c);
            y += lh;
        }
        // buttons: the action (accent) and Close
        self.close = None;
        if let Some(label) = action {
            let by = y + t.s(12.0);
            let rr = t.s(4.0) as f32;
            let ah = self.canvas.measure_text(label, bf).1;
            self.canvas.fill_round_rect(x, by, a_w, btn_h, rr, t.accent);
            self.canvas.draw_text(label, x + bpad, by + (btn_h - ah) / 2, bf, Color::rgb(0xFF, 0xFF, 0xFF));
            let ch = self.canvas.measure_text(&close, bf).1;
            let c_x = x + a_w + gap;
            self.canvas.fill_round_rect(c_x, by, c_w, btn_h, rr, t.text.alpha(if light { 0.06 } else { 0.08 }));
            self.canvas.stroke_round_rect_r(c_x, by, c_w, btn_h, rr, t.dim.alpha(0.30));
            self.canvas.draw_text(&close, c_x + bpad, by + (btn_h - ch) / 2, bf, t.text);
            self.close = Some((c_x, by, c_w, btn_h));
        }
        // WINDOWS_STATS_DEBUG_DUMP=<dir>: each card as drawn (toast-1.bmp, toast-2.bmp ...)
        if let Some(dir) = std::env::var_os("WINDOWS_STATS_DEBUG_DUMP") {
            static SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            let _ = self.canvas.save_bmp(&std::path::Path::new(&dir).join(format!("toast-{n}.bmp")));
        }
        unsafe {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
            let work = mi.rcWork;
            let margin = t.s(12.0);
            let (px, py) = (work.right - w - margin, work.bottom - h - margin);
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, px, py, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if let Err(e) = self.canvas.present_at(self.hwnd, px, py) {
                crate::log!("toast UpdateLayeredWindow failed: {e}");
            }
            SetTimer(self.hwnd, TOAST_TIMER, if action.is_some() { SHOW_ACTION_MS } else { SHOW_MS }, None);
        }
        self.visible = true;
    }
}
