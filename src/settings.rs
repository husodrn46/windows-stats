//! The settings window: a navigation column on the left, rows of settings on the right, in
//! the Analog look of the panels (a device body, engraved lines, physical keys with LEDs). Drawn with the same canvas as the strip (DirectWrite
//! text, antialiased shapes) in immediate mode: every paint lays the page out again and records
//! the clickable areas with what a click does (`Effect`); `App::apply_settings` carries it out,
//! saves the config and refreshes the strip, so a change is visible at once.

use crate::alerts::Metric;
use crate::analog::{self, Palette};
use crate::canvas::{Canvas, Color, FontSpec, FW_NORMAL, FW_SEMIBOLD};
use crate::config::Config;
use crate::i18n::{t, tf};
use crate::metrics::MetricsData;
use crate::util::{pcwstr, wide};
use crate::widgets::{Kind, Theme};
use windows::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::*;

const W_DIP: f32 = 900.0;
const H_DIP: f32 = 640.0;
const NAV_DIP: f32 = 200.0;
const FW_BOLD: i32 = 700;

/// What a click on a control does.
pub enum Effect {
    Page(usize),
    /// change the config (saved and applied by the app)
    Cfg(Box<dyn Fn(&mut Config)>),
    Autostart(bool),
    /// open a file, folder or URL with the shell
    Open(String),
    /// pick the language from a menu at the pointer
    LanguageMenu,
    /// ask GitHub for a newer release now
    UpdateCheck,
    /// download, verify and install the release found by the last check
    UpdateInstall,
    /// forget the saved AI sessions
    AiClear,
    /// put the MCP setup for AI apps on the clipboard
    McpCopy,
}

struct Hit {
    rect: RECT,
    effect: Effect,
}

pub struct Settings {
    pub hwnd: HWND,
    canvas: Canvas,
    pub visible: bool,
    pub page: usize,
    scroll: i32,
    /// content height of the last paint, for clamping the scroll
    content_h: i32,
    hits: Vec<Hit>,
    mouse: Option<(i32, i32)>,
}

pub const PAGES: &[&str] = &["settings.page_general", "settings.page_appearance", "settings.page_widgets", "settings.page_sensors", "settings.page_alerts", "settings.page_ai", "settings.page_privacy", "settings.page_about"];
/// Pages opened from cards in the corner.
pub const PAGE_APPEARANCE: usize = 1;
pub const PAGE_ALERTS: usize = 4;
pub const PAGE_AI: usize = 5;
pub const PAGE_ABOUT: usize = 7;

impl Settings {
    pub fn new(hinstance: HINSTANCE, class: &str) -> Option<Self> {
        let cls = wide(class);
        let title = wide(&t("settings.title"));
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                pcwstr(&cls),
                pcwstr(&title),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_THICKFRAME,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                10,
                10,
                None,
                None,
                hinstance,
                None,
            )
            .ok()?
        };
        // tests open a given page: WINDOWS_STATS_SETTINGS_PAGE=<0..7>
        let page = std::env::var("WINDOWS_STATS_SETTINGS_PAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(0).min(PAGES.len() - 1);
        Some(Self { hwnd, canvas: Canvas::new(), visible: false, page, scroll: 0, content_h: 0, hits: Vec::new(), mouse: None })
    }

    fn dpi(&self) -> u32 {
        crate::util::dpi_for_window(self.hwnd).unwrap_or(96)
    }

    /// Bring the window up (centred on the primary work area the first time).
    pub fn show(&mut self, light: bool) {
        let s = self.dpi() as f32 / 96.0;
        unsafe {
            let title = wide(&t("settings.title"));
            let _ = SetWindowTextW(self.hwnd, pcwstr(&title));
            // dark title bar to match the content
            let dark: i32 = if light { 0 } else { 1 };
            let _ = DwmSetWindowAttribute(self.hwnd, windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(20), &dark as *const _ as *const _, 4);
            if !self.visible {
                let (w, h) = ((W_DIP * s) as i32, (H_DIP * s) as i32);
                let mut work = RECT::default();
                let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
                let x = work.left + (work.right - work.left - w) / 2;
                let y = work.top + (work.bottom - work.top - h) / 2;
                let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER);
            }
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = InvalidateRect(self.hwnd, None, false);
        }
        self.visible = true;
    }

    pub fn hide(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        self.visible = false;
    }

    pub fn invalidate(&self) {
        if self.visible {
            unsafe {
                let _ = InvalidateRect(self.hwnd, None, false);
            }
        }
    }

    pub fn wheel(&mut self, delta: i32) {
        let step = (40.0 * self.dpi() as f32 / 96.0) as i32;
        self.scroll = (self.scroll - delta.signum() * step).max(0);
        self.invalidate();
    }

    /// Mouse moved (client coords): true when the hover changed.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> bool {
        let before = self.hit_index(self.mouse);
        self.mouse = Some((x, y));
        before != self.hit_index(self.mouse)
    }

    pub fn mouse_leave(&mut self) {
        self.mouse = None;
        self.invalidate();
    }

    fn hit_index(&self, at: Option<(i32, i32)>) -> Option<usize> {
        let (x, y) = at?;
        self.hits.iter().position(|h| x >= h.rect.left && x < h.rect.right && y >= h.rect.top && y < h.rect.bottom)
    }

    pub fn over_control(&self, x: i32, y: i32) -> bool {
        self.hit_index(Some((x, y))).is_some()
    }

    /// The effect of a click at (x, y), taken out of the hit list (it is rebuilt on the next paint).
    pub fn click(&mut self, x: i32, y: i32) -> Option<Effect> {
        let i = self.hit_index(Some((x, y)))?;
        let hit = self.hits.swap_remove(i);
        if let Effect::Page(p) = hit.effect {
            self.page = p;
            self.scroll = 0;
            self.invalidate();
            return None;
        }
        Some(hit.effect)
    }

    /// The navigation column: a slightly darker panel with an engraved edge, the app's mark,
    /// one key per page (the open one raised, its LED lit), the grille and the version. Kept
    /// out of `paint`: inlined there, x86 instruction selection ran out of memory (rustc 1.99).
    #[inline(never)]
    fn draw_nav(&mut self, th: &Theme, pal: &Palette, hover: Option<(i32, i32)>, nav: i32, h: i32) {
        let nav_bg = pal.body.mix(pal.body_lo, if pal.light { 0.35 } else { 0.6 });
        self.canvas.fill_rect(0, 0, nav, h, nav_bg);
        self.canvas.fill_rect(nav - 1, 0, 1, h, pal.hair);
        self.canvas.fill_rect(nav, 0, 1, h, pal.hair_hi);
        let nf = FontSpec { px: th.s(13.0), weight: FW_NORMAL, mono: false };
        let tf = FontSpec { px: th.s(15.0), weight: FW_BOLD, mono: false };
        // the app's mark, then the name
        let (ix, iy, is) = (th.s(18.0), th.s(20.0), th.s(24.0));
        app_mark(&mut self.canvas, ix, iy, is, pal);
        let name_h = self.canvas.measure_text("Windows Stats", tf).1;
        self.canvas.draw_text("Windows Stats", ix + is + th.s(10.0), iy + (is - name_h) / 2, tf, th.text);
        let mut y = th.s(64.0);
        let item_h = th.s(36.0);
        for (i, key) in PAGES.iter().enumerate() {
            let r = RECT { left: th.s(10.0), top: y, right: nav - th.s(10.0), bottom: y + item_h };
            let hovered = hover.map_or(false, |(mx, my)| mx >= r.left && mx < r.right && my >= r.top && my < r.bottom);
            let mut dy = 0;
            if i == self.page {
                // the open page is a raised key
                dy = analog::key(&mut self.canvas, (r.left, r.top, r.right - r.left, item_h), th.s(6.0) as f32, false, hovered, pal).1;
            } else if hovered {
                self.canvas.fill_round_rect(r.left, r.top, r.right - r.left, item_h, th.s(6.0) as f32, pal.ink.alpha(0.05));
            }
            let led_r = th.s(2.5) as f32;
            analog::led(&mut self.canvas, (r.left + th.s(14.0)) as f32, (y + dy + item_h / 2) as f32, led_r, i == self.page, pal);
            let label = t(key);
            let lh = self.canvas.measure_text(&label, nf).1;
            self.canvas.draw_text(&label, r.left + th.s(26.0), y + dy + (item_h - lh) / 2, nf, th.text);
            self.hits.push(Hit { rect: r, effect: Effect::Page(i) });
            y += item_h + th.s(2.0);
        }
        // bottom: the speaker grille and the version on an LCD-like label
        let vf = FontSpec::mono(th.s(10.0), FW_SEMIBOLD);
        let ver = format!("V{}", crate::about::VERSION);
        let vh = self.canvas.measure_text(&ver, vf).1;
        let by = h - th.s(18.0) - vh;
        let gw = th.s(58.0);
        analog::grille(&mut self.canvas, th.s(18.0), by, gw, vh + th.s(4.0), th.s(5.0), pal);
        self.canvas.draw_text(&ver, th.s(18.0) + gw + th.s(10.0), by + th.s(2.0), vf, th.dim);
    }

    /// WM_PAINT: lay the page out with the current config and data, then copy it to the window.
    pub fn paint(&mut self, base: &Theme, cfg: &Config, m: &MetricsData, autostart: bool, update: &crate::update::State) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let (w, h) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
        let mut th = base.clone();
        th.scale = self.dpi() as f32 / 96.0;
        self.canvas.resize(w, h);
        self.hits.clear();
        let light = th.light;
        let pal = Palette::new(light, th.accent);
        th.text = pal.ink;
        th.dim = pal.dim;
        analog::body(&mut self.canvas, (0, 0, w, h), 0.0, &pal, 255);

        // page content, scrolled
        let nav = th.s(NAV_DIP);
        let max_scroll = (self.content_h - h + th.s(24.0)).max(0);
        self.scroll = self.scroll.min(max_scroll);
        let hover = self.mouse;
        let mut ui = Ui { c: &mut self.canvas, t: &th, pal: &pal, x: nav + th.s(24.0), w: w - nav - th.s(48.0), y: th.s(20.0) - self.scroll, hits: &mut self.hits, mouse: hover, clip_top: 0 };
        match self.page {
            0 => page_general(&mut ui, cfg, autostart),
            1 => page_appearance(&mut ui, cfg),
            2 => page_widgets(&mut ui, cfg, m),
            3 => page_sensors(&mut ui, cfg, m),
            4 => page_alerts(&mut ui, cfg, m),
            5 => page_ai(&mut ui, cfg, m),
            6 => page_privacy(&mut ui, cfg),
            _ => page_about(&mut ui, update),
        }
        self.content_h = ui.y + self.scroll;

        // navigation column on top of everything scrolled under it
        self.draw_nav(&th, &pal, hover, nav, h);

        if let Some(dir) = std::env::var_os("WINDOWS_STATS_DEBUG_DUMP") {
            let _ = self.canvas.save_bmp(&std::path::Path::new(&dir).join(format!("settings-{}.bmp", self.page)));
        }
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            self.canvas.paint_dc(hdc);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }
}

struct Ui<'a> {
    c: &'a mut Canvas,
    t: &'a Theme,
    pal: &'a Palette,
    /// left edge and width of the content column
    x: i32,
    w: i32,
    y: i32,
    hits: &'a mut Vec<Hit>,
    mouse: Option<(i32, i32)>,
    clip_top: i32,
}

impl Ui<'_> {
    fn f(&self, dip: f32, weight: i32) -> FontSpec {
        FontSpec { px: self.t.s(dip), weight, mono: false }
    }

    fn hovered(&self, r: &RECT) -> bool {
        self.mouse.map_or(false, |(x, y)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    fn hit(&mut self, r: RECT, e: Effect) {
        if r.bottom > self.clip_top {
            self.hits.push(Hit { rect: r, effect: e });
        }
    }

    fn heading(&mut self, text: &str) {
        let f = self.f(24.0, FW_BOLD);
        let (_, h) = self.c.draw_text(text, self.x, self.y, f, self.t.text);
        self.y += h + self.t.s(16.0);
    }

    /// An engraved caption in mono capitals over a group of rows.
    fn section(&mut self, text: &str) {
        self.y += self.t.s(12.0);
        let f = FontSpec::mono(self.t.s(10.0), FW_SEMIBOLD);
        let caps = crate::i18n::upper(text);
        let h = self.c.measure_text(&caps, f).1;
        // three short accent bars in front, like the ones on the app's mark
        let (bar, gap) = (self.t.s(2.0).max(1), self.t.s(1.5).max(1));
        let foot = self.y + (h + self.t.s(8.0)) / 2;
        for (k, dip) in [5.0f32, 8.0, 6.5].into_iter().enumerate() {
            let bh = self.t.s(dip);
            self.c.fill_rect(self.x + k as i32 * (bar + gap), foot - bh, bar, bh, self.pal.cell);
        }
        self.c.draw_text(&caps, self.x + 3 * (bar + gap) + self.t.s(5.0), self.y, f, self.t.dim);
        self.y += h + self.t.s(6.0);
    }

    /// LCD glass across the column: an optional caption in glowing capitals over a line of
    /// text, with `art` px kept free on the left for a picture. Returns the glass rectangle.
    #[inline(never)]
    fn lcd(&mut self, head: Option<&str>, text: &str, art: i32) -> (i32, i32, i32, i32) {
        let hf = FontSpec::mono(self.t.s(11.0), FW_SEMIBOLD);
        let tf = FontSpec::mono(self.t.s(11.0), FW_NORMAL);
        let (pad, ring) = (self.t.s(14.0), self.t.s(3.0));
        let tx = self.x + ring + pad + art;
        let avail = self.x + self.w - ring - pad - tx;
        let head = head.map(crate::i18n::upper);
        let lines = wrap(self.c, text, tf, avail);
        let lh = self.c.measure_text("Ag", tf).1;
        let head_h = if head.is_some() { self.c.measure_text("Ag", hf).1 + self.t.s(3.0) } else { 0 };
        let text_h = head_h + lh * lines.len() as i32;
        let min_h = if art > 0 { art + ring * 2 } else { 0 };
        let h = (text_h + pad * 2).max(min_h);
        let (x, y, w) = (self.x, self.y, self.w);
        analog::well(self.c, x, y, w, h, self.t.s(11.0) as f32, self.pal);
        let glass = (x + ring, y + ring, w - ring * 2, h - ring * 2);
        analog::glass(self.c, glass.0, glass.1, glass.2, glass.3, self.t.s(8.0) as f32);
        let mut ty = y + (h - text_h) / 2;
        if let Some(head) = head {
            self.c.draw_text(&head, tx, ty, hf, self.pal.lcd_text);
            ty += head_h;
        }
        let ink = if head_h > 0 { self.pal.cell.alpha(0.85) } else { self.pal.lcd_text };
        for line in lines {
            self.c.draw_text(&line, tx, ty, tf, ink);
            ty += lh;
        }
        self.y += h + self.t.s(14.0);
        glass
    }

    fn note(&mut self, text: &str) {
        let f = self.f(12.0, FW_NORMAL);
        for line in wrap(self.c, text, f, self.w) {
            let (_, h) = self.c.draw_text(&line, self.x, self.y, f, self.t.dim);
            self.y += h;
        }
        self.y += self.t.s(10.0);
    }

    /// A card row: title (and a dimmer description) on the left; returns the y of the row and
    /// its height so the caller can place a control on the right.
    fn row(&mut self, title: &str, desc: &str) -> (i32, i32) {
        let cw = self.t.s(250.0).min(self.w / 2);
        self.row_ex(title, desc, cw, 0)
    }

    /// A row with `control_w` px kept free on the right for the text, and `extra_h` px more
    /// height below the text (a second line of controls); the text sits at the top then.
    fn row_ex(&mut self, title: &str, desc: &str, control_w: i32, extra_h: i32) -> (i32, i32) {
        let tf = self.f(13.5, FW_SEMIBOLD);
        let df = self.f(11.5, FW_NORMAL);
        let pad = self.t.s(14.0);
        let text_w = self.w - pad * 2 - control_w;
        let th = self.c.measure_text(title, tf).1;
        let dlines = if desc.is_empty() { Vec::new() } else { wrap(self.c, desc, df, text_w) };
        let dh = self.c.measure_text("X", df).1;
        let h = (pad * 2 + th + dh * dlines.len() as i32).max(self.t.s(58.0)) + extra_h;
        // rows are not cards: an engraved line closes each one
        analog::hair(self.c, self.x, self.y + h, self.w, self.t.s(2.0), self.pal);
        let text_h = th + dh * dlines.len() as i32;
        let mut ty = if extra_h > 0 { self.y + pad } else { self.y + (h - text_h) / 2 };
        self.c.draw_text_clipped(title, self.x + pad, ty, text_w, tf, self.t.text);
        ty += th;
        for l in &dlines {
            self.c.draw_text(l, self.x + pad, ty, df, self.t.dim);
            ty += dh;
        }
        let top = self.y;
        self.y += h + self.t.s(4.0);
        (top, h)
    }

    /// Toggle switch at the right end of a row.
    fn toggle(&mut self, row: (i32, i32), on: bool, e: Effect) {
        let (tw, thh) = (self.t.s(40.0), self.t.s(20.0));
        let x = self.x + self.w - self.t.s(16.0) - tw;
        let y = row.0 + (row.1 - thh) / 2;
        let rad = thh as f32 / 2.0;
        let r = RECT { left: x - self.t.s(8.0), top: row.0, right: self.x + self.w, bottom: row.0 + row.1 };
        let hov = self.hovered(&r);
        // a sunk track (accent when on) and a raised knob
        let p = self.pal;
        let track = if on { if hov { p.cell_hi } else { p.cell } } else if hov { p.key_lo.mix(p.ink, 0.08) } else { p.key_lo };
        self.c.fill_round_rect(x, y, tw, thh, rad, track);
        self.c.stroke_round_rect_r(x, y, tw, thh, rad, p.edge.alpha(0.6));
        let kr = rad - self.t.s(2.5) as f32;
        let kx = if on { (x + tw) as f32 - rad } else { x as f32 + rad };
        self.c.fill_circle(kx, y as f32 + rad + 1.0, kr, Color::rgb(0, 0, 0).alpha(0.18));
        self.c.fill_circle(kx, y as f32 + rad, kr, if p.light { Color::rgb(0xFB, 0xFB, 0xF9) } else { p.key.mix(Color::rgb(255, 255, 255), 0.35) });
        let label = crate::i18n::upper(&t(if on { "settings.on" } else { "settings.off" }));
        let f = FontSpec::mono(self.t.s(10.0), FW_SEMIBOLD);
        let (lw, lh) = self.c.measure_text(&label, f);
        self.c.draw_text(&label, x - self.t.s(10.0) - lw, y + (thh - lh) / 2, f, self.t.dim);
        self.hit(r, e);
    }

    /// Segmented choice at the right end of a row; `effects[i]` runs when option i is clicked.
    fn segmented(&mut self, row: (i32, i32), options: &[String], selected: Option<usize>, effects: Vec<Effect>) {
        // a group of physical keys; the chosen one is pressed and its LED is lit
        let f = self.f(12.0, FW_SEMIBOLD);
        let pad = self.t.s(11.0);
        let led = self.t.s(10.0);
        let gap = self.t.s(6.0);
        let hh = self.t.s(30.0);
        let widths: Vec<i32> = options.iter().map(|o| self.c.measure_text(o, f).0 + pad * 2 + led).collect();
        let total: i32 = widths.iter().sum::<i32>() + gap * (options.len() as i32 - 1).max(0);
        let mut x = self.x + self.w - self.t.s(4.0) - total;
        let y = row.0 + (row.1 - hh) / 2;
        let rad = self.t.s(6.0) as f32;
        for (i, (o, e)) in options.iter().zip(effects).enumerate() {
            let r = RECT { left: x, top: y, right: x + widths[i], bottom: y + hh };
            let on = selected == Some(i);
            let hov = self.hovered(&r);
            let (ink, dy) = analog::key(self.c, (x, y, widths[i], hh), rad, on, hov, self.pal);
            let (tw, th) = self.c.measure_text(o, f);
            // only the chosen key shows its LED; the others centre their label on the whole face
            let tx = if on {
                let lr = self.t.s(2.5) as f32;
                analog::led(self.c, (x + pad) as f32 + lr, (y + dy + hh / 2) as f32, lr, true, self.pal);
                x + pad + led + (widths[i] - pad * 2 - led - tw) / 2
            } else {
                x + (widths[i] - tw) / 2
            };
            self.c.draw_text(o, tx, y + dy + (hh - th) / 2, f, ink);
            self.hit(r, e);
            x += widths[i] + gap;
        }
    }

    /// A push button; `right` = at the right end of a row, else at the cursor (`self.y`) left.
    fn button(&mut self, row: Option<(i32, i32)>, label: &str, e: Effect) -> RECT {
        self.button_ex(row, label, e, false)
    }

    /// The button a page leads with, in the accent colour.
    fn lead_button(&mut self, row: (i32, i32), label: &str, e: Effect) -> RECT {
        self.button_ex(Some(row), label, e, true)
    }

    fn button_size(&mut self, label: &str) -> (i32, i32) {
        let tw = self.c.measure_text(label, self.f(12.0, FW_SEMIBOLD)).0;
        (tw + self.t.s(28.0), self.t.s(30.0))
    }

    fn button_ex(&mut self, row: Option<(i32, i32)>, label: &str, e: Effect, lead: bool) -> RECT {
        let (bw, bh) = self.button_size(label);
        let (x, y) = match row {
            Some(r) => (self.x + self.w - self.t.s(4.0) - bw, r.0 + (r.1 - bh) / 2),
            None => (self.x, self.y),
        };
        let r = self.key_at(x, y, label, e, lead);
        if row.is_none() {
            self.y += bh + self.t.s(8.0);
        }
        r
    }

    /// Buttons side by side at the cursor, wrapping when the column is full.
    #[inline(never)]
    fn buttons(&mut self, items: Vec<(String, Effect)>) {
        let gap = self.t.s(8.0);
        let mut x = self.x;
        let mut bh = 0;
        for (label, e) in items {
            let (bw, h) = self.button_size(&label);
            if x > self.x && x + bw > self.x + self.w {
                x = self.x;
                self.y += h + gap;
            }
            self.key_at(x, self.y, &label, e, false);
            x += bw + gap;
            bh = h;
        }
        self.y += bh + self.t.s(12.0);
    }

    #[inline(never)]
    fn key_at(&mut self, x: i32, y: i32, label: &str, e: Effect, lead: bool) -> RECT {
        let f = self.f(12.0, FW_SEMIBOLD);
        let (tw, th) = self.c.measure_text(label, f);
        let (bw, bh) = self.button_size(label);
        let r = RECT { left: x, top: y, right: x + bw, bottom: y + bh };
        let hov = self.hovered(&r);
        let rad = self.t.s(6.0) as f32;
        let (ink, dy) = if lead {
            analog::accent_key(self.c, (x, y, bw, bh), rad, hov, self.pal)
        } else {
            analog::key(self.c, (x, y, bw, bh), rad, false, hov, self.pal)
        };
        self.c.draw_text(label, x + (bw - tw) / 2, y + dy + (bh - th) / 2, f, ink);
        self.hit(r, e);
        r
    }

    /// [−] value [+] at the right end of a row, `right_offset` px further left.
    fn stepper(&mut self, row: (i32, i32), right_offset: i32, value: &str, minus: Effect, plus: Effect) {
        self.stepper_w(row, right_offset, 76.0, ("\u{2212}", "+"), value, minus, plus);
    }

    /// `stepper` with a value field `value_dip` wide and its own button symbols.
    fn stepper_w(&mut self, row: (i32, i32), right_offset: i32, value_dip: f32, symbols: (&str, &str), value: &str, minus: Effect, plus: Effect) {
        // two small keys with the value between them in the mono face
        let f = self.f(12.5, FW_SEMIBOLD);
        let vf = FontSpec::mono(self.t.s(11.5), FW_SEMIBOLD);
        let bw = self.t.s(28.0);
        let vw = self.t.s(value_dip);
        let total = bw * 2 + vw;
        let x = self.x + self.w - self.t.s(4.0) - total - right_offset;
        let y = row.0 + (row.1 - bw) / 2;
        let rad = self.t.s(6.0) as f32;
        for (i, (sym, e)) in [(symbols.0, minus), (symbols.1, plus)].into_iter().enumerate() {
            let bx = if i == 0 { x } else { x + bw + vw };
            let r = RECT { left: bx, top: y, right: bx + bw, bottom: y + bw };
            let hov = self.hovered(&r);
            let (ink, dy) = analog::key(self.c, (bx, y, bw, bw), rad, false, hov, self.pal);
            let (sw, sh) = self.c.measure_text(sym, f);
            self.c.draw_text(sym, bx + (bw - sw) / 2, y + dy + (bw - sh) / 2, f, ink);
            self.hit(r, e);
        }
        let (tw, th) = self.c.measure_text(value, vf);
        self.c.draw_text(value, x + bw + (vw - tw) / 2, y + (bw - th) / 2, vf, self.t.text);
    }

    /// Colour squares at the right end of a row.
    fn swatches(&mut self, row: (i32, i32), current: &str) {
        // round buttons with a light top; the chosen one wears a dark ring
        let s = self.t.s(22.0);
        let gap = self.t.s(7.0);
        let n = crate::widgets::PALETTE.len() as i32;
        let mut x = self.x + self.w - self.t.s(4.0) - n * s - (n - 1) * gap;
        let y = row.0 + (row.1 - s) / 2;
        let tau = std::f32::consts::PI * 2.0;
        for (name, title, c) in crate::widgets::PALETTE {
            let col = crate::widgets::named_color(name).unwrap_or(*c);
            let r = RECT { left: x, top: y, right: x + s, bottom: y + s };
            let (cx, cy, rad) = (x as f32 + s as f32 / 2.0, y as f32 + s as f32 / 2.0, s as f32 / 2.0);
            self.c.fill_circle(cx, cy + 1.0, rad, Color::rgb(0, 0, 0).alpha(0.16));
            self.c.fill_circle(cx, cy, rad, col);
            self.c.fill_circle(cx, cy - rad * 0.35, rad * 0.55, Color::rgb(255, 255, 255).alpha(0.16));
            self.c.stroke_arc(cx, cy, rad - 0.5, 1.0, 0.0, tau, self.pal.edge.alpha(0.5));
            if *name == current || self.hovered(&r) {
                let a = if *name == current { 1.0 } else { 0.45 };
                self.c.stroke_arc(cx, cy, rad + self.t.s(3.0) as f32, self.t.s(2.0) as f32, 0.0, tau, self.pal.ink.alpha(a));
            }
            let n = name.to_string();
            let _ = title;
            self.hit(r, Effect::Cfg(Box::new(move |c: &mut Config| c.accent = n.clone())));
            x += s + gap;
        }
    }
}

/// Word-wrap `text` to `max_w` pixels.
/// The app's mark: three dark bars on an accent tile `size` px square.
fn app_mark(c: &mut Canvas, x: i32, y: i32, size: i32, pal: &Palette) {
    let u = size as f32 / 24.0;
    let px = |v: f32| (v * u).round() as i32;
    c.fill_round_rect(x, y, size, size, 6.0 * u, pal.cell);
    let bar = px(3.0).max(1);
    for (k, f) in [0.45f32, 0.75, 0.6].into_iter().enumerate() {
        let bh = (size as f32 * f * 0.62).round() as i32;
        let bx = x + px(6.0) + k as i32 * (bar + px(1.5));
        c.fill_rect(bx, y + size - px(6.0) - bh, bar, bh, Color::rgb(0x1B, 0x1C, 0x1C).alpha(0.85));
    }
}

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
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn cfg_fx(f: impl Fn(&mut Config) + 'static) -> Effect {
    Effect::Cfg(Box::new(f))
}

fn page_general(ui: &mut Ui, cfg: &Config, autostart: bool) {
    ui.heading(&t("settings.page_general"));
    let r = ui.row(&t("menu.start_with_windows"), &t("settings.autostart_desc"));
    ui.toggle(r, autostart, Effect::Autostart(!autostart));

    let r = ui.row(&t("menu.language"), &t("settings.language_desc"));
    let current = if cfg.language == "auto" { t("menu.lang_system") } else { crate::i18n::LOCALES.iter().find(|l| l.0 == cfg.language).map(|l| l.1.to_string()).unwrap_or_default() };
    ui.button(Some(r), &format!("{current}  \u{25BE}"), Effect::LanguageMenu);

    let r = ui.row(&t("menu.theme"), "");
    let opts = [("auto", "menu.theme_auto"), ("dark", "menu.theme_dark"), ("light", "menu.theme_light")];
    let sel = opts.iter().position(|o| o.0 == cfg.theme);
    ui.segmented(r, &opts.iter().map(|o| t(o.1)).collect::<Vec<_>>(), sel, opts.iter().map(|o| {
        let v = o.0.to_string();
        cfg_fx(move |c| c.theme = v.clone())
    }).collect());

    let r = ui.row(&t("menu.update_interval"), &t("settings.interval_desc"));
    let sel = crate::config::INTERVALS.iter().position(|v| *v == cfg.update_ms);
    ui.segmented(r, &crate::config::INTERVALS.iter().map(|ms| crate::interval_title(*ms)).collect::<Vec<_>>(), sel, crate::config::INTERVALS.iter().map(|ms| {
        let v = *ms;
        cfg_fx(move |c| c.update_ms = v)
    }).collect());

    ui.section(&t("settings.taskbar"));
    let r = ui.row(&t("menu.position"), &t("settings.position_desc"));
    let sel = Some(if cfg.position == "left" { 0 } else { 1 });
    ui.segmented(r, &[t("settings.left"), t("settings.right")], sel, vec![cfg_fx(|c| c.position = "left".into()), cfg_fx(|c| c.position = "right".into())]);

    let r = ui.row(&t("settings.mode"), &t("settings.mode_desc"));
    let sel = Some(if cfg.mode == "floating" { 1 } else { 0 });
    ui.segmented(r, &[t("settings.mode_auto"), t("settings.mode_floating")], sel, vec![cfg_fx(|c| c.mode = "auto".into()), cfg_fx(|c| c.mode = "floating".into())]);

    ui.section(&t("settings.measuring"));
    let r = ui.row(&t("settings.cpu_utility"), &t("settings.cpu_utility_desc"));
    let on = cfg.cpu_utility;
    ui.toggle(r, on, cfg_fx(move |c| c.cpu_utility = !on));

    let r = ui.row(&t("menu.top_processes"), &t("settings.top_desc"));
    let sel = crate::TOP_COUNTS.iter().position(|n| *n == cfg.top_processes);
    ui.segmented(r, &crate::TOP_COUNTS.iter().map(|n| n.to_string()).collect::<Vec<_>>(), sel, crate::TOP_COUNTS.iter().map(|n| {
        let v = *n;
        cfg_fx(move |c| c.top_processes = v)
    }).collect());
}

fn page_appearance(ui: &mut Ui, cfg: &Config) {
    ui.heading(&t("settings.page_appearance"));
    let r = ui.row(&t("menu.accent_colour"), "");
    ui.swatches(r, &cfg.accent);

    let r = ui.row(&t("menu.font_size"), &t("settings.font_size_desc"));
    ui.stepper(
        r,
        0,
        &crate::font_size_label(cfg.font_scale),
        cfg_fx(|c| c.font_scale = crate::font_step(c.font_scale, -1)),
        cfg_fx(|c| c.font_scale = crate::font_step(c.font_scale, 1)),
    );

    // installed families of the list, plus a family set in config.toml
    let mut families: Vec<String> = crate::FONT_FAMILIES.iter().filter(|f| f.is_empty() || crate::canvas::font_installed(f)).map(|f| f.to_string()).collect();
    if !families.contains(&cfg.font_family) {
        families.push(cfg.font_family.clone());
    }
    let cur = families.iter().position(|f| *f == cfg.font_family).unwrap_or(0);
    let pick = |i: usize| {
        let v = families[i % families.len()].clone();
        cfg_fx(move |c| c.font_family = v.clone())
    };
    let shown = if cfg.font_family.is_empty() { t("settings.font_default") } else { cfg.font_family.clone() };
    let r = ui.row(&t("settings.font_family"), "");
    ui.stepper_w(r, 0, 150.0, ("\u{2039}", "\u{203A}"), &shown, pick(cur + families.len() - 1), pick(cur + 1));

    let r = ui.row(&t("menu.chart_width"), "");
    let sel = crate::CHART_WIDTHS.iter().position(|c| c.0 == cfg.chart_width);
    ui.segmented(r, &crate::CHART_WIDTHS.iter().map(|c| t(c.1)).collect::<Vec<_>>(), sel, crate::CHART_WIDTHS.iter().map(|c| {
        let v = c.0;
        cfg_fx(move |cf| cf.chart_width = v)
    }).collect());

    let r = ui.row(&t("settings.chart_style"), &t("settings.chart_style_desc"));
    let sel = crate::CHART_STYLES.iter().position(|s| s.0 == cfg.chart_style);
    ui.segmented(r, &crate::CHART_STYLES.iter().map(|s| t(s.1)).collect::<Vec<_>>(), sel, crate::CHART_STYLES.iter().map(|s| {
        let v = s.0.to_string();
        cfg_fx(move |c| c.chart_style = v.clone())
    }).collect());

    let r = ui.row(&t("menu.bar_width"), "");
    let sel = crate::widgets::BAR_WIDTHS.iter().position(|b| b.0 == cfg.bar_width);
    ui.segmented(r, &crate::widgets::BAR_WIDTHS.iter().map(|b| t(b.2)).collect::<Vec<_>>(), sel, crate::widgets::BAR_WIDTHS.iter().map(|b| {
        let v = b.0.to_string();
        cfg_fx(move |c| c.bar_width = v.clone())
    }).collect());

    let r = ui.row(&t("menu.labels"), &t("settings.labels_desc"));
    let on = cfg.labels;
    ui.toggle(r, on, cfg_fx(move |c| c.labels = !on));

    // Windows' own switch wins: say so instead of showing a setting that does nothing
    let desc = if crate::anim::system_enabled() { t("settings.animations_desc") } else { format!("{} {}", t("settings.animations_desc"), t("settings.animations_windows_off")) };
    let r = ui.row(&t("settings.animations"), &desc);
    let on = cfg.animations;
    ui.toggle(r, on, cfg_fx(move |c| c.animations = !on));

    let r = ui.row(&t("menu.popup_opacity"), "");
    let sel = crate::POPUP_OPACITY.iter().position(|o| o.0 == cfg.popup_opacity);
    ui.segmented(r, &crate::POPUP_OPACITY.iter().map(|o| t(o.1)).collect::<Vec<_>>(), sel, crate::POPUP_OPACITY.iter().map(|o| {
        let v = o.0.to_string();
        cfg_fx(move |c| c.popup_opacity = v.clone())
    }).collect());

    ui.section(&t("module.cpu"));
    let r = ui.row(&t("menu.show_pe_splitter"), "");
    let on = cfg.split_pe_cores;
    ui.toggle(r, on, cfg_fx(move |c| c.split_pe_cores = !on));
    let r = ui.row(&t("menu.group_pe_cores"), "");
    let on = cfg.group_pe_cores;
    ui.toggle(r, on, cfg_fx(move |c| c.group_pe_cores = !on));
}

fn page_widgets(ui: &mut Ui, cfg: &Config, m: &MetricsData) {
    ui.heading(&t("settings.page_widgets"));
    ui.note(&t("settings.widgets_desc"));
    ui.section(&t("settings.shown"));
    let n = cfg.widgets.len();
    for (i, name) in cfg.widgets.iter().enumerate() {
        let Some((kind, _, title)) = crate::widgets::CATALOG.iter().find(|(_, n, _)| n == name) else { continue };
        let r = ui.row(&format!("{}  \u{00B7}  {}", kind.title(), t(title)), "");
        let bw = ui.t.s(34.0);
        let (y, h) = r;
        // remove, down, up from the right
        let mut x = ui.x + ui.w - ui.t.s(16.0) - bw;
        for (sym, enabled, e) in [
            ("\u{2715}", true, {
                let nm = name.clone();
                cfg_fx(move |c| c.widgets.retain(|w| *w != nm))
            }),
            ("\u{2193}", i + 1 < n, cfg_fx(move |c| if i + 1 < c.widgets.len() { c.widgets.swap(i, i + 1) })),
            ("\u{2191}", i > 0, cfg_fx(move |c| if i > 0 && i < c.widgets.len() { c.widgets.swap(i, i - 1) })),
        ] {
            let rr = RECT { left: x, top: y + (h - bw) / 2, right: x + bw, bottom: y + (h + bw) / 2 };
            let hov = ui.hovered(&rr) && enabled;
            let (ink, dy) = analog::key(ui.c, (rr.left, rr.top, bw, bw), ui.t.s(6.0) as f32, false, hov, ui.pal);
            let f = ui.f(13.0, FW_NORMAL);
            let (sw, sh) = ui.c.measure_text(sym, f);
            ui.c.draw_text(sym, x + (bw - sw) / 2, rr.top + dy + (bw - sh) / 2, f, if enabled { ink } else { ink.alpha(0.3) });
            if enabled {
                ui.hit(rr, e);
            }
            x -= bw + ui.t.s(6.0);
        }
    }
    ui.section(&t("settings.available"));
    for (kind, name, title) in crate::widgets::CATALOG {
        if cfg.widgets.iter().any(|w| w == name) {
            continue;
        }
        let available = match kind {
            Kind::Gpu => m.gpu_available,
            Kind::Battery => crate::widgets::battery_available(m, &cfg.accessory_pins),
            _ => true,
        };
        let desc = if available { String::new() } else { t("popup.not_available") };
        let r = ui.row(&format!("{}  \u{00B7}  {}", kind.title(), t(title)), &desc);
        if available {
            let nm = name.to_string();
            ui.button(Some(r), &t("settings.add"), cfg_fx(move |c| crate::widgets::toggle_widget(&mut c.widgets, &nm)));
        }
    }
    ui.section(&t("accessories.title"));
    ui.note(&t("accessories.description"));
    if m.accessory_batteries.is_empty() {
        ui.note(&t("accessories.empty"));
    }
    for device in &m.accessory_batteries {
        let pinned = cfg.accessory_pins.iter().any(|p| p == &device.id);
        let r = ui.row(&device.name, &crate::util::format_pct(device.level as f32 / 100.0));
        if pinned || cfg.accessory_pins.len() < 2 {
            let id = device.id.clone();
            ui.toggle(r, pinned, cfg_fx(move |c| c.toggle_accessory_pin(&id)));
        }
    }
    // Retain disconnected selections for reconnect, but allow removing them without the device.
    for (index, id) in cfg.accessory_pins.iter().enumerate() {
        if !m.accessory_batteries.iter().any(|d| &d.id == id) {
            let r = ui.row(&tf("accessories.unavailable", &[("number", &(index + 1).to_string())]), &t("accessories.retained"));
            let id = id.clone();
            ui.toggle(r, true, cfg_fx(move |c| c.toggle_accessory_pin(&id)));
        }
    }
    if cfg.accessory_pins.len() >= 2 {
        ui.note(&t("accessories.limit"));
    }
    ui.section(&t("menu.colour"));
    for k in crate::widgets::MODULES {
        if matches!(k, Kind::Battery | Kind::Mascot) {
            continue;
        }
        let key = crate::module_key(*k);
        let current = cfg.colors.get(key).map(String::as_str).unwrap_or("accent");
        let r = ui.row(&k.title(), "");
        let modes = [("accent", "menu.accent"), ("utilization", "menu.by_utilisation"), ("mono", "menu.monochrome")];
        let sel = modes.iter().position(|m| m.0 == current);
        ui.segmented(r, &modes.iter().map(|m| t(m.1)).collect::<Vec<_>>(), sel, modes.iter().map(|md| {
            let (v, k) = (md.0.to_string(), key.to_string());
            cfg_fx(move |c| {
                if v == "accent" {
                    c.colors.remove(&k);
                } else {
                    c.colors.insert(k.clone(), v.clone());
                }
                c.utilization_colors = false;
            })
        }).collect());
    }
}

fn page_alerts(ui: &mut Ui, cfg: &Config, m: &MetricsData) {
    ui.heading(&t("settings.page_alerts"));
    ui.note(&t("settings.alerts_desc"));
    let on = cfg.stability_cards;
    let r = ui.row(&t("stability.setting"), &t("stability.setting_desc"));
    ui.toggle(r, on, cfg_fx(move |c| c.stability_cards = !on));
    for (i, rule) in cfg.alerts.iter().enumerate() {
        let measured = rule.metric.value(m).is_some();
        let cond = if rule.metric.is_capture() {
            tf("settings.alert_capture", &[("limit", &rule.metric.format(rule.threshold))])
        } else if rule.metric == Metric::MemGrowth {
            tf("settings.alert_growth", &[("limit", &rule.metric.format(rule.threshold))])
        } else if rule.metric == Metric::Offline {
            tf("settings.alert_offline", &[("limit", &rule.metric.format(rule.threshold))])
        } else if rule.above { tf("settings.alert_above", &[("limit", &rule.metric.format(rule.threshold)), ("seconds", &rule.seconds.to_string())]) } else { tf("settings.alert_below", &[("limit", &rule.metric.format(rule.threshold))]) };
        let desc = if measured { cond } else { format!("{cond} \u{00B7} {}", t("settings.not_measured")) };
        let second = ui.t.s(46.0);
        let full = ui.row_ex(&t(rule.metric.key()), &desc, ui.t.s(150.0), second);
        // first line: the switch; second line: limit and duration
        let top = (full.0, full.1 - second);
        let r = (full.0 + full.1 - second - ui.t.s(8.0), second);
        let on = rule.enabled;
        ui.toggle(top, on, cfg_fx(move |c| if let Some(x) = c.alerts.get_mut(i) { x.enabled = !on }));
        let lf = ui.f(12.0, FW_NORMAL);
        let lw = ui.c.measure_text(&t("settings.limit"), lf);
        let lx = ui.x + ui.w - ui.t.s(16.0) - ui.t.s(136.0) - ui.t.s(10.0) - lw.0;
        ui.c.draw_text(&t("settings.limit"), lx, r.0 + (r.1 - lw.1) / 2, lf, ui.t.dim);
        let step = if rule.metric == Metric::MemGrowth { 0.5 } else if rule.metric == Metric::Offline { 1.0 } else { 5.0 };
        // disk space: 1 GB steps up to 10 GB, 5 GB above
        let disk = rule.metric == Metric::DiskFree;
        let (lo, hi) = if rule.metric == Metric::MemGrowth {
            (0.5, 8.0)
        } else if disk {
            (1.0, 200.0)
        } else if rule.metric == Metric::Offline {
            (1.0, 60.0)
        } else if rule.metric.is_capture() {
            (5.0, 240.0)
        } else if rule.metric.is_temperature() {
            (30.0, 110.0)
        } else {
            (5.0, 100.0)
        };
        let off = 0;
        ui.stepper(
            r,
            off,
            &rule.metric.format(rule.threshold),
            cfg_fx(move |c| if let Some(x) = c.alerts.get_mut(i) { x.threshold = (x.threshold - if disk && x.threshold <= 10.0 { 1.0 } else { step }).max(lo) }),
            cfg_fx(move |c| if let Some(x) = c.alerts.get_mut(i) { x.threshold = (x.threshold + if disk && x.threshold < 10.0 { 1.0 } else { step }).min(hi) }),
        );
        if rule.above && !rule.metric.own_duration() {
            // the duration block sits left of the limit label, however long the label is in this
            // language ("Limit", "Grenzwert", "Giới hạn"); 190 px for a short one, as before
            let off2 = ui.t.s(162.0) + lw.0.max(ui.t.s(28.0));
            let dw = ui.c.measure_text(&t("settings.duration"), lf);
            let dx = ui.x + ui.w - ui.t.s(16.0) - off2 - ui.t.s(136.0) - ui.t.s(10.0) - dw.0;
            ui.c.draw_text(&t("settings.duration"), dx, r.0 + (r.1 - dw.1) / 2, lf, ui.t.dim);
            ui.stepper(
                r,
                off2,
                &format!("{} {}", rule.seconds, t("settings.seconds_short")),
                cfg_fx(move |c| if let Some(x) = c.alerts.get_mut(i) { x.seconds = x.seconds.saturating_sub(10) }),
                cfg_fx(move |c| if let Some(x) = c.alerts.get_mut(i) { x.seconds = (x.seconds + 10).min(600) }),
            );
        }
    }
    let _ = Metric::ALL;
}

fn page_ai(ui: &mut Ui, cfg: &Config, m: &MetricsData) {
    ui.heading(&t("settings.page_ai"));
    ui.note(&t("ai.desc"));
    let on = cfg.ai_watch == Some(true);
    let r = ui.row(&t("ai.watch"), &t("ai.watch_desc"));
    ui.toggle(r, on, cfg_fx(move |c| c.ai_watch = Some(!on)));

    ui.section(&t("ai.sessions"));
    if let Some(s) = m.ai_live.as_ref().filter(|_| on) {
        ui.row(&crate::i18n::tf("ai.now", &[("name", &crate::aiwatch::title(s))]), &crate::aiwatch::summary(s));
    }
    let recent = crate::aiwatch::recent(10);
    if recent.is_empty() {
        let text = t(if on {
            "ai.none_yet"
        } else if cfg.ai_watch.is_none() {
            "ai.none_unasked"
        } else {
            "ai.none_off"
        });
        // Tuş asleep on a little LCD
        let sprite = crate::widgets::mascot::Sprite::asleep(ui.t.scale);
        let (gx, gy, _, gh) = ui.lcd(None, &text, sprite.w + ui.t.s(8.0));
        sprite.paint(ui.c, gx + ui.t.s(12.0), gy + (gh - sprite.h) / 2);
    } else {
        for s in &recent {
            ui.row(&format!("{} \u{00B7} {}", crate::aiwatch::when(s.start), crate::aiwatch::title(s)), &crate::aiwatch::summary(s));
        }
        ui.button(None, &t("ai.clear"), Effect::AiClear);
    }

    ui.section(&t("ai.mcp"));
    ui.note(&t("ai.mcp_desc"));
    ui.button(None, &t("ai.mcp_copy"), Effect::McpCopy);
}

fn page_privacy(ui: &mut Ui, cfg: &Config) {
    ui.heading(&t("settings.page_privacy"));
    ui.note(&t("settings.privacy_desc"));
    let r = ui.row(&t("settings.ping"), &t("settings.ping_desc"));
    let hosts = ["", "1.1.1.1", "8.8.8.8"];
    let sel = hosts.iter().position(|h| *h == cfg.ping_host);
    ui.segmented(r, &[t("settings.off"), "1.1.1.1".into(), "8.8.8.8".into()], sel, hosts.iter().map(|h| {
        let v = h.to_string();
        cfg_fx(move |c| c.ping_host = v.clone())
    }).collect());
    let on = cfg.update_check == Some(true);
    let r = ui.row(&t("update.auto"), &t("update.auto_desc"));
    ui.toggle(r, on, cfg_fx(move |c| c.update_check = Some(!on)));
    let on = cfg.history;
    let r = ui.row(&t("settings.history"), &t("settings.history_desc"));
    ui.toggle(r, on, cfg_fx(move |c| c.history = !on));
    ui.section(&t("settings.files"));
    let dir = crate::util::config_dir();
    ui.buttons(vec![
        (t("settings.open_folder"), Effect::Open(dir.display().to_string())),
        (t("settings.open_history"), Effect::Open(crate::history::dir().display().to_string())),
        (t("menu.open_config"), Effect::Open(Config::path().display().to_string())),
        (t("settings.open_log"), Effect::Open(crate::util::log_path().display().to_string())),
    ]);
}

#[inline(never)]
fn page_about(ui: &mut Ui, update: &crate::update::State) {
    about_header(ui);
    let f = ui.f(12.0, FW_NORMAL);
    for text in [tf("about.based_on", &[("author", crate::about::UPSTREAM_AUTHOR)]), t("settings.inspired")] {
        for line in wrap(ui.c, &text, f, ui.w) {
            let (_, h) = ui.c.draw_text(&line, ui.x, ui.y, f, ui.t.dim);
            ui.y += h;
        }
        ui.y += ui.t.s(2.0);
    }
    ui.y += ui.t.s(8.0);
    update_section(ui, update);
    ui.y += ui.t.s(8.0);
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf()));
    let local = |name: &str| dir.as_ref().map(|d| d.join(name)).filter(|p| p.exists()).map(|p| p.display().to_string());
    let mut links = vec![(t("about.license"), Effect::Open(local("LICENSE.txt").unwrap_or_else(|| crate::about::UPSTREAM_LICENSE_URL.to_string())))];
    if let Some(p) = local("THIRD-PARTY-NOTICES.txt") {
        links.push((t("settings.notices"), Effect::Open(p)));
    }
    links.push(("github.com/mgvs/winstats".into(), Effect::Open(crate::about::UPSTREAM_URL.to_string())));
    links.push(("github.com/exelban/stats".into(), Effect::Open("https://github.com/exelban/stats".to_string())));
    ui.buttons(links);
}

/// Settings > About: the app's mark, its name and the version on a small LCD.
#[inline(never)]
fn about_header(ui: &mut Ui) {
    let tile = ui.t.s(52.0);
    app_mark(ui.c, ui.x, ui.y, tile, ui.pal);
    let nx = ui.x + tile + ui.t.s(16.0);
    let nf = ui.f(26.0, FW_BOLD);
    let (_, nh) = ui.c.draw_text("Windows Stats", nx, ui.y - ui.t.s(4.0), nf, ui.t.text);
    let pitch = ui.t.s(3.0).max(3);
    let ver = crate::about::VERSION;
    let (pad, ring) = (ui.t.s(7.0), ui.t.s(2.0));
    let (bw, bh) = (analog::dot_width(ver, pitch) + pad * 2 + ring * 2, pitch * 7 + pad * 2 + ring * 2);
    let by = ui.y - ui.t.s(4.0) + nh;
    analog::well(ui.c, nx, by, bw, bh, ui.t.s(6.0) as f32, ui.pal);
    analog::glass(ui.c, nx + ring, by + ring, bw - ring * 2, bh - ring * 2, ui.t.s(4.0) as f32);
    analog::dot_text(ui.c, ver, nx + ring + pad, by + ring + pad, pitch, ui.pal);
    ui.y += tile.max(by + bh - ui.y) + ui.t.s(18.0);
}

/// Settings > About: the update status in a card, with the action that fits it.
fn update_section(ui: &mut Ui, update: &crate::update::State) {
    use crate::update::{Failure, State};
    ui.section(&t("update.section"));
    match update {
        State::Idle => {
            let r = ui.row(&t("update.idle"), &t("update.idle_desc"));
            ui.lead_button(r, &t("update.check"), Effect::UpdateCheck);
        }
        State::Checking => {
            ui.row(&t("update.checking"), "");
        }
        State::UpToDate => {
            let r = ui.row(&t("update.up_to_date"), &tf("update.up_to_date_desc", &[("version", crate::about::VERSION)]));
            ui.button(Some(r), &t("update.check"), Effect::UpdateCheck);
        }
        State::Available(rel) => {
            let title = tf("update.available", &[("version", &rel.name)]);
            if crate::update::can_install() {
                let r = ui.row(&title, &t("update.available_desc"));
                ui.lead_button(r, &tf("update.install", &[("version", &rel.name)]), Effect::UpdateInstall);
            } else {
                let r = ui.row(&title, &t("update.portable"));
                ui.button(Some(r), &t("update.download_page"), Effect::Open(rel.page.clone()));
            }
            ui.button(None, &t("update.notes"), Effect::Open(rel.page.clone()));
        }
        State::Downloading(rel) => {
            ui.row(&tf("update.downloading", &[("version", &rel.name)]), &t("update.downloading_desc"));
        }
        State::Failed(kind) => {
            let key = match kind {
                Failure::Network => "update.err_network",
                Failure::Answer => "update.err_answer",
                Failure::Verify => "update.err_verify",
                Failure::Install => "update.err_install",
            };
            let r = ui.row(&t("update.failed"), &t(key));
            ui.button(Some(r), &t("update.retry"), Effect::UpdateCheck);
        }
    }
}

fn page_sensors(ui: &mut Ui, cfg: &Config, m: &MetricsData) {
    ui.heading(&t("settings.page_sensors"));
    ui.note(&t("settings.sensors_desc"));
    let available = crate::sensorhost::helper_path().is_some();
    let desc = if available { t("settings.lhm_desc") } else { format!("{} {}", t("settings.lhm_desc"), t("settings.helper_missing")) };
    let r = ui.row(&t("settings.lhm"), &desc);
    let on = cfg.lhm_sensors;
    if available || on {
        ui.toggle(r, on, cfg_fx(move |c| c.lhm_sensors = !on));
    }
    if on {
        ui.note(&t("settings.lhm_admin_disabled"));
    }
    let status = if !on {
        t("popup.helper_off")
    } else if m.helper_restarting {
        t("popup.helper_restarting")
    } else if !m.helper.running {
        t("popup.helper_starting")
    } else if m.helper.elevated && m.helper.pawnio {
        t("popup.helper_full")
    } else if m.helper.elevated {
        t("popup.helper_no_driver")
    } else {
        t("popup.helper_limited")
    };
    // the driver state is only known while the helper runs
    let text = if m.helper.running {
        let pawn = if m.helper.pawnio { t("settings.pawnio_yes") } else { t("settings.pawnio_no") };
        format!("{status} \u{00B7} {pawn}")
    } else {
        status
    };
    ui.y += ui.t.s(4.0);
    ui.lcd(Some(&t("settings.status")), &text, 0);
    ui.section(&t("popup.why_missing"));
    ui.note(&t("settings.pawnio_long"));
    ui.buttons(vec![
        (t("settings.pawnio_site"), Effect::Open("https://pawnio.eu".to_string())),
        ("LibreHardwareMonitor (MPL-2.0)".into(), Effect::Open("https://github.com/LibreHardwareMonitor/LibreHardwareMonitor".to_string())),
    ]);
}
