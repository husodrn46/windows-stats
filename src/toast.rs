//! Notifications as a small card in the corner above the taskbar, drawn like the popups.
//! Self-drawn rather than a Windows toast: unpackaged apps need a registered app id and a Start
//! menu shortcut for those, and this works the same on every machine.
//!
//! A card is a small Analog device: an LED (amber for a warning, the accent for news) and the
//! title in capitals, the value on a little LCD when there is one ("86 °C", "0.3.1"), a short
//! text and, when a click leads somewhere, two keys: the action ("Reliability Monitor",
//! "Storage settings") and Close. A click anywhere but Close runs the action, as before.

use crate::analog::{self, Palette};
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
const W_DIP: f32 = 360.0;
/// a warning's LED
const AMBER: Color = Color::rgb(0xF0, 0xA3, 0x3A);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// something happened (a threshold, a restart): amber
    Warning,
    /// news, a model session, an update: the accent colour
    Info,
}

/// What a card says.
pub struct Card<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// drawn on the card's LCD when it can be drawn in dots ("86 °C", "0.3.1")
    pub value: Option<&'a str>,
    pub tone: Tone,
    /// the label of the button that does what a click does; None: no buttons
    pub action: Option<&'a str>,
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
        self.close.is_some_and(|(cx, cy, cw, ch)| x >= cx && x < cx + cw && y >= cy && y < cy + ch)
    }

    /// Show a card in the bottom-right corner of the primary monitor's work area.
    pub fn show(&mut self, t: &Theme, light: bool, card: Card) {
        let Card { title, body, value, tone, action } = card;
        let p = Palette::new(light, t.accent);
        // the LED: amber for a warning, the accent for news
        let led_p = if tone == Tone::Warning { Palette::new(light, AMBER) } else { p };
        let (blur, sh_dy) = (t.s(10.0), t.s(2.0));
        let sh = blur + sh_dy;
        let pad = t.s(14.0);
        let hf = FontSpec::mono(t.s(11.0), FW_SEMIBOLD);
        let bf = FontSpec { px: t.s(12.5), weight: FW_NORMAL, mono: false };
        let sf = FontSpec { px: t.s(11.5), weight: FW_NORMAL, mono: false };
        let kf = FontSpec { px: t.s(12.0), weight: FW_SEMIBOLD, mono: false };
        let value = value.map(|v| v.replace(' ', "")).filter(|v| !v.is_empty() && analog::dot_ok(v));
        let (pitch, ring, lpad) = (t.s(3.0).max(3), t.s(2.0), t.s(8.0));
        let lcd = value.as_ref().map(|v| ((analog::dot_width(v, pitch) + (lpad + ring) * 2).max(t.s(72.0)), pitch * 7 + (lpad + ring) * 2));
        let x = pad + lcd.map_or(0, |(lw, _)| lw + t.s(12.0));
        // buttons: the action and Close side by side at the right; a long translation widens the card
        let (bpad, gap, btn_h) = (t.s(12.0), t.s(6.0), t.s(26.0));
        let close = crate::i18n::t("toast.close");
        let a_w = action.map(|l| self.canvas.measure_text(l, kf).0 + bpad * 2).unwrap_or(0);
        let c_w = self.canvas.measure_text(&close, kf).0 + bpad * 2;
        let mut w = t.s(W_DIP);
        if action.is_some() {
            w = w.max(pad + a_w + gap + c_w + pad);
        }
        // the title in capitals after the LED; the first paragraph of the text, then smaller ones
        let led_w = t.s(14.0);
        let head = wrap(&mut self.canvas, &crate::i18n::upper(title), hf, w - pad * 2 - led_w);
        let head_lh = self.canvas.measure_text("Ag", hf).1;
        let mut lines: Vec<(String, bool)> = Vec::new();
        for (i, paragraph) in body.split('\n').filter(|p| !p.is_empty()).enumerate() {
            let f = if i == 0 { bf } else { sf };
            lines.extend(wrap(&mut self.canvas, paragraph, f, w - x - pad).into_iter().map(|l| (l, i == 0)));
        }
        let (blh, slh) = (self.canvas.measure_text("Ag", bf).1, self.canvas.measure_text("Ag", sf).1);
        let text_h: i32 = lines.iter().map(|(_, first)| if *first { blh } else { slh }).sum();
        let top = pad + head_lh * head.len() as i32 + t.s(10.0);
        let mid = text_h.max(lcd.map_or(0, |(_, lh)| lh));
        let buttons = action.map(|_| t.s(12.0) + btn_h + t.s(4.0)).unwrap_or(0);
        let h = top + mid + buttons + pad;
        self.canvas.resize(w + sh * 2, h + sh * 2);
        self.canvas.clear();
        let r = t.s(12.0) as f32;
        self.canvas.fill_shadow(sh, sh, w, h, r, blur as f32, sh_dy, Color::rgba(0, 0, 0, if light { 46 } else { 110 }));
        analog::body(&mut self.canvas, (sh, sh, w, h), r, &p, 252);
        let (ox, oy) = (sh, sh);
        // header: LED and title
        let led_r = t.s(3.0) as f32;
        analog::led(&mut self.canvas, (ox + pad) as f32 + led_r, (oy + pad + head_lh / 2) as f32, led_r, true, &led_p);
        let mut y = oy + pad;
        for l in &head {
            self.canvas.draw_text(l, ox + pad + led_w, y, hf, p.ink);
            y += head_lh;
        }
        // the value on LCD glass
        let my = oy + top;
        if let (Some(v), Some((lw, lh))) = (value.as_ref(), lcd) {
            let ly = my + (mid - lh) / 2;
            analog::well(&mut self.canvas, ox + pad, ly, lw, lh, t.s(7.0) as f32, &p);
            analog::glass(&mut self.canvas, ox + pad + ring, ly + ring, lw - ring * 2, lh - ring * 2, t.s(5.0) as f32);
            let vx = ox + pad + (lw - analog::dot_width(v, pitch)) / 2;
            analog::dot_text(&mut self.canvas, v, vx, ly + ring + lpad, pitch, &p);
        }
        // text: the first paragraph in ink, the rest dimmer
        let mut y = my + (mid - text_h) / 2;
        for (l, first) in &lines {
            let (f, c, lh) = if *first { (bf, p.ink, blh) } else { (sf, p.dim, slh) };
            self.canvas.draw_text(l, ox + x, y, f, c);
            y += lh;
        }
        // buttons at the bottom right: the action (an accent key for news) and Close
        self.close = None;
        if let Some(label) = action {
            let by = oy + top + mid + t.s(12.0);
            let rad = t.s(6.0) as f32;
            let c_x = ox + w - pad - c_w;
            let a_x = c_x - gap - a_w;
            let ka = (a_x, by, a_w, btn_h);
            let (ink, dy) = if tone == Tone::Info { analog::accent_key(&mut self.canvas, ka, rad, false, &p) } else { analog::key(&mut self.canvas, ka, rad, false, false, &p) };
            let (tw, th) = self.canvas.measure_text(label, kf);
            self.canvas.draw_text(label, a_x + (a_w - tw) / 2, by + dy + (btn_h - th) / 2, kf, ink);
            let (ink, dy) = analog::key(&mut self.canvas, (c_x, by, c_w, btn_h), rad, false, false, &p);
            let (tw, th) = self.canvas.measure_text(&close, kf);
            self.canvas.draw_text(&close, c_x + (c_w - tw) / 2, by + dy + (btn_h - th) / 2, kf, ink);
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
            // the card's own edge sits `margin` inside the work area; its shadow reaches past that
            let (px, py) = (work.right - margin - w - sh, work.bottom - margin - h - sh);
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, px, py, w + sh * 2, h + sh * 2, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if let Err(e) = self.canvas.present_at(self.hwnd, px, py) {
                crate::log!("toast UpdateLayeredWindow failed: {e}");
            }
            SetTimer(self.hwnd, TOAST_TIMER, if action.is_some() { SHOW_ACTION_MS } else { SHOW_MS }, None);
        }
        self.visible = true;
    }
}

/// Word-wrap `text` to `max_w` px.
fn wrap(c: &mut Canvas, text: &str, f: FontSpec, max_w: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if line.is_empty() || c.measure_text(&cand, f).0 <= max_w {
            line = cand;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        }
    }
    lines.push(line);
    lines
}
