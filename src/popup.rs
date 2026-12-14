//! Click popup: a top-level layered window anchored to the clicked widget
//! showing details for that module. Content is drawn with the same Canvas as the strip.

use crate::analog;
use crate::canvas::{Canvas, Color, FW_NORMAL, FW_SEMIBOLD, FontSpec, RED, YELLOW};
use crate::metrics::MetricsData;
use crate::util::{format_bytes, format_bytes_rate, format_duration, pcwstr, wide};
use crate::i18n::{t, tf};
use crate::widgets::{Kind, Theme};
use std::time::Instant;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, GetDC, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, ReleaseDC};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The panel is a small device lying across: the LCD screen on the left, readings on the right.
const WIDTH_DIP: f32 = 620.0;
const PAD_DIP: f32 = 16.0;
const RADIUS_DIP: f32 = 14.0;
const SHADOW_DIP: f32 = 14.0;


/// timer id of the copy flash on the popup window
pub const COPY_TIMER: usize = 7;
/// timer id of the slide-in when the popup opens
pub const ANIM_TIMER: usize = 10;
const COPY_FLASH_SECS: f32 = 0.8;

/// Geometry of the last drawn pie chart, in window coordinates, for hover hit-testing.
#[derive(Clone, Default)]
pub struct PieGeom {
    cx: f32,
    cy: f32,
    r: f32,
    /// (start, end) angles per slice, radians from 12 o'clock clockwise
    slices: Vec<(f32, f32)>,
}

/// What a click on a popup row does.
#[derive(Clone, Debug)]
pub enum Action {
    /// include / exclude a network interface (by alias) in the widget and the chart
    ToggleNet(String),
    /// include / exclude a physical disk (by model)
    ToggleDisk(String),
    /// Navigate the accessory list without persisting or changing device selection.
    AccessoryPage(bool),
    /// pin a process row (its icon becomes a kill button); the index is the row in the list
    LockProc(usize, crate::metrics::processes::ProcInfo),
    /// terminate the process
    KillProc(u32),
    /// show / hide the download (true) or upload series in the network chart
    ToggleNetSeries(bool),
    /// put the text on the clipboard (IP, MAC)
    Copy(String),
    /// open Windows Reliability Monitor (the stability rows)
    Reliability,
    /// the panels' chart: the last minutes (false) or the last 24 hours (true)
    Range(bool),
}

/// A clickable row rectangle, in content coords.
#[derive(Clone)]
struct Hit {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    action: Action,
}

/// A label that did not fit and was drawn with an ellipsis; hovering it shows the full text.
#[derive(Clone)]
struct Tip {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    font: FontSpec,
    text: String,
}

/// A pinned process row: keeps showing this process (the last known values once it drops out of
/// the top list) and offers the kill button in place of the icon.
struct Lock {
    row: usize,
    snap: crate::metrics::processes::ProcInfo,
}

pub struct Popup {
    pub hwnd: HWND,
    /// hovered pie slice, highlighted on the next render
    pub hover: Option<usize>,
    accessory_page: usize,
    pie: Option<PieGeom>,
    /// truncated labels of the last render, in content coords
    tips: Vec<Tip>,
    /// clickable rows of the last render, in content coords
    hits: Vec<Hit>,
    /// text just copied to the clipboard and when: its segment lights up for a moment
    copied: Option<(String, Instant)>,
    /// pinned process rows
    locks: Vec<Lock>,
    /// the process list as shown when the mouse entered it: rows keep their places while the
    /// mouse is over the list so a click lands on the row that was aimed at
    frozen: Option<Vec<crate::metrics::processes::ProcInfo>>,
    /// the panels show the last 24 hours instead of the last minutes (the tabs under the title)
    pub day: bool,
    /// index of the hit under the mouse; a change redraws (hover highlights)
    hit_hover: Option<usize>,
    /// mouse position in content coords while it is over the popup
    mouse: Option<(i32, i32)>,
    /// hovered truncated label, drawn as a tooltip on the next render
    tip: Option<usize>,
    /// content offset inside the window (set by render)
    pad: i32,
    canvas: Canvas,
    content: Canvas,
    /// executable icons for the process lists
    icons: crate::procicon::IconCache,
    /// layered window under the popup carrying its soft shadow (the non-layered modes cannot
    /// paint outside their own rectangle); transparent to the mouse, never activated
    shadow: HWND,
    shadow_canvas: Canvas,
    pub kind: Option<Kind>,
    /// index of the strip widget the popup belongs to: a click on it closes the popup, a click
    /// on another widget of the same module just hands the popup over
    widget: Option<usize>,
    pub visible: bool,
    pub hidden_at: Option<Instant>,
    anchor: RECT,
    tray: RECT,
    light: bool,
    /// height fixed while the popup stays open, so content changes do not make it jump
    locked_h: i32,
    /// what the fixed height was computed for: row counts that change the layout (an adapter
    /// or a drive came or went); a change lets the height be recomputed
    shape: Option<(Kind, usize, usize, usize, usize)>,
    /// how the window background is drawn: DWM acrylic or the self-drawn layered card
    /// the best background this Windows offers (Layered when DWM refused)
    native: crate::backdrop::Mode,
    /// the background in use: `native`, or the accent policy for "more transparent"
    backdrop: crate::backdrop::Mode,
    /// what the DWM background was last set up for: mode, dark theme, opacity
    applied: Option<(crate::backdrop::Mode, bool, crate::backdrop::Opacity)>,
    /// background opacity from the menu
    pub opacity: crate::backdrop::Opacity,
    /// for re-creating the window: DWM does not take a backdrop change on a window that has had one
    hinstance: HINSTANCE,
    class: String,
    /// slide in when opened (the app's "Animations" and Windows' animation effects)
    pub animate: bool,
    /// slide-in under way: when it began, where the window ends up (top-left, shadow margin
    /// included), the offset it starts from, and the halo of the shadow window to move along
    anim: Option<Instant>,
    anim_to: (i32, i32),
    anim_from: (i32, i32),
    anim_halo: Option<i32>,
}

/// The popup window with the background for `opacity`; returns it with the mode in use and the
/// native mode, which drops to Layered when DWM refuses every backdrop.
fn create_window(hinstance: HINSTANCE, class: &str, native: crate::backdrop::Mode, opacity: crate::backdrop::Opacity) -> Option<(HWND, crate::backdrop::Mode, crate::backdrop::Mode)> {
    use crate::backdrop::{Mode, apply, mode_for};
    let cls = wide(class);
    let title = wide("Windows Stats popup");
    let want = mode_for(native, opacity);
    let layered = if want == Mode::Layered { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) };
    // DWM gives a backdrop only to framed windows; the frame itself is cut away in WM_NCCALCSIZE
    let style = if want == Mode::Layered { WS_POPUP } else { WS_POPUP | WS_THICKFRAME };
    let hwnd = unsafe {
        CreateWindowExW(layered | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, pcwstr(&cls), pcwstr(&title), style, 0, 0, 10, 10, None, None, hinstance, None).ok()?
    };
    if want == Mode::Layered || apply(hwnd, want, false, opacity) {
        return Some((hwnd, want, native));
    }
    if want != native && apply(hwnd, native, false, opacity) {
        crate::log!("popup backdrop {want:?} refused, using {native:?}");
        return Some((hwnd, native, native));
    }
    crate::log!("popup backdrop {want:?} refused, falling back to a layered window");
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, WS_POPUP.0 as _);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0 as _);
    }
    Some((hwnd, Mode::Layered, Mode::Layered))
}

impl Popup {
    pub fn new(hinstance: HINSTANCE, class: &str, opacity: crate::backdrop::Opacity) -> Option<Self> {
        // the device body is painted by the app: always the layered window, whatever DWM offers
        let (hwnd, backdrop, native) = create_window(hinstance, class, crate::backdrop::Mode::Layered, opacity)?;
        let shadow = unsafe {
            let cls = wide("WindowsStatsShadow");
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                pcwstr(&cls),
                pcwstr(&cls),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                hinstance,
                None,
            )
            .unwrap_or_default()
        };
        Some(Self {
            hwnd,
            shadow,
            shadow_canvas: Canvas::new(),
            hinstance,
            class: class.to_string(),
            animate: false,
            anim: None,
            anim_to: (0, 0),
            anim_from: (0, 0),
            anim_halo: None,
            native,
            backdrop,
            applied: None,
            opacity,
            canvas: Canvas::new(),
            content: Canvas::new(),
            icons: Default::default(),
            kind: None,
            widget: None,
            hover: None,
            pie: None,
            tips: Vec::new(),
            hits: Vec::new(),
            copied: None,
            locks: Vec::new(),
            frozen: None,
            day: false,
            hit_hover: None,
            mouse: None,
            tip: None,
            pad: 0,
            visible: false,
            hidden_at: None,
            anchor: RECT::default(),
            tray: RECT::default(),
            light: false,
            locked_h: 0,
            shape: None,
            accessory_page: 0,
        })
    }

    /// Called from the strip's click handler. `anchor` and `tray` are screen rects.
    pub fn toggle(&mut self, kind: Kind, widget: usize, anchor: RECT, tray: RECT) -> bool {
        let just_hidden = self.hidden_at.map(|t| t.elapsed().as_millis() < 300).unwrap_or(false);
        // "open" also covers the popup the click itself just deactivated (and so hid)
        let open = self.visible || (!self.visible && just_hidden);
        let same = self.kind == Some(kind);
        if open && same && self.widget == Some(widget) {
            if self.visible {
                self.hide("toggle");
            }
            return false;
        }
        if open && same {
            // another widget of the same module: the popup stays where it is and now belongs
            // to that widget; re-shown in place when the click had deactivated it
            self.widget = Some(widget);
            if self.visible {
                return false;
            }
            self.visible = true;
            return true;
        }
        self.kind = Some(kind);
        self.widget = Some(widget);
        self.anchor = anchor;
        self.tray = tray;
        self.visible = true;
        self.locked_h = 0;
        self.hover = None;
        self.pie = None;
        self.tips.clear();
        self.hits.clear();
        self.tip = None;
        self.hit_hover = None;
        self.mouse = None;
        if !same {
            self.locks.clear();
        }
        self.frozen = None;
        true
    }

    /// Light up the segment holding `text` (just copied); a timer redraws until the flash ends.
    pub fn flash_copied(&mut self, text: &str) {
        self.copied = Some((text.to_string(), Instant::now()));
        unsafe {
            SetTimer(self.hwnd, COPY_TIMER, 30, None);
        }
    }

    /// Progress of the copy flash in 0..1; ends it (and its timer) when over.
    fn copy_progress(&mut self) -> Option<(String, f32)> {
        let (text, at) = self.copied.clone()?;
        let p = at.elapsed().as_secs_f32() / COPY_FLASH_SECS;
        if p >= 1.0 {
            self.copied = None;
            unsafe {
                let _ = KillTimer(self.hwnd, COPY_TIMER);
            }
            return None;
        }
        Some((text, p))
    }

    /// Pin / unpin a process row (a click on the row).
    pub fn toggle_lock(&mut self, row: usize, p: crate::metrics::processes::ProcInfo) {
        if let Some(i) = self.locks.iter().position(|l| l.row == row) {
            self.locks.remove(i);
        } else {
            self.locks.retain(|l| l.snap.pid != p.pid);
            self.locks.push(Lock { row, snap: p });
        }
    }

    pub fn unlock(&mut self, pid: u32) {
        self.locks.retain(|l| l.snap.pid != pid);
    }

    /// The mouse left the window: drop the hover state; true when a redraw is needed.
    pub fn mouse_leave(&mut self) -> bool {
        let changed = self.mouse.is_some() || self.tip.is_some() || self.hover.is_some();
        self.mouse = None;
        self.tip = None;
        self.hover = None;
        self.hit_hover = None;
        self.frozen = None;
        changed
    }

    fn hit_at(&self, x: i32, y: i32) -> Option<&Hit> {
        let (cx, cy) = (x - self.pad, y - self.pad);
        self.hits.iter().find(|h| cx >= h.x && cx < h.x + h.w && cy >= h.y && cy < h.y + h.h)
    }

    /// Something clickable under (x, y) in window coords.
    pub fn change_accessory_page(&mut self, next: bool, device_count: usize) {
        let pages = accessory_page_count(device_count);
        self.accessory_page = if next { self.accessory_page.saturating_add(1).min(pages - 1) } else { self.accessory_page.saturating_sub(1) };
        self.locked_h = 0;
        self.mouse_leave();
    }

    pub fn click_target(&self, x: i32, y: i32) -> bool {
        self.hit_at(x, y).is_some()
    }

    /// The action of the row under (x, y), if any.
    pub fn click(&self, x: i32, y: i32) -> Option<Action> {
        self.hit_at(x, y).map(|h| h.action.clone())
    }

    /// Where the slide-in has the window now, and how opaque (layered windows fade in too).
    fn anim_now(&self) -> (i32, i32, u8) {
        let (x, y) = self.anim_to;
        let Some(start) = self.anim else { return (x, y, 255) };
        let e = crate::anim::ease_out(crate::anim::progress(start, crate::anim::PANEL_MS));
        let left = 1.0 - e;
        let (ox, oy) = self.anim_from;
        ((x as f32 + ox as f32 * left).round() as i32, (y as f32 + oy as f32 * left).round() as i32, (255.0 * e).round().clamp(1.0, 255.0) as u8)
    }

    /// ANIM_TIMER: move the window one step of the slide-in; nothing is redrawn.
    pub fn anim_step(&mut self) {
        let (x, y, alpha) = self.anim_now();
        unsafe {
            if self.native == crate::backdrop::Mode::Layered {
                let _ = self.canvas.present_at_alpha(self.hwnd, x, y, alpha);
            } else {
                let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
                let _ = SetWindowPos(self.hwnd, None, x, y, 0, 0, flags);
                if let Some(halo) = self.anim_halo {
                    let _ = SetWindowPos(self.shadow, None, x - halo, y - halo, 0, 0, flags);
                }
            }
        }
        let over = self.anim.map_or(true, |s| crate::anim::progress(s, crate::anim::PANEL_MS) >= 1.0);
        if over {
            self.stop_anim();
        }
    }

    fn stop_anim(&mut self) {
        self.anim = None;
        unsafe {
            let _ = KillTimer(self.hwnd, ANIM_TIMER);
        }
    }

    pub fn hide(&mut self, reason: &str) {
        if self.visible {
            let _ = reason;
            self.stop_anim();
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                let _ = ShowWindow(self.shadow, SW_HIDE);
            }
            self.visible = false;
            self.hidden_at = Some(Instant::now());
        }
    }

    /// Mouse moved over the popup (window coords): returns true when the hovered slice or
    /// truncated label changed.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> bool {
        let (cx, cy) = (x - self.pad, y - self.pad);
        let tip = self.tips.iter().position(|t| cx >= t.x && cx < t.x + t.w && cy >= t.y && cy < t.y + t.h);
        let mut changed = false;
        if tip != self.tip {
            self.tip = tip;
            changed = true;
        }
        self.mouse = Some((cx, cy));
        let over = self.hits.iter().position(|h| cx >= h.x && cx < h.x + h.w && cy >= h.y && cy < h.y + h.h);
        if over != self.hit_hover {
            self.hit_hover = over;
            changed = true;
        }
        let hit = self.pie.as_ref().and_then(|p| {
            let dx = x as f32 + 0.5 - p.cx;
            let dy = y as f32 + 0.5 - p.cy;
            if (dx * dx + dy * dy).sqrt() > p.r + 2.0 {
                return None;
            }
            let mut a = dx.atan2(-dy);
            if a < 0.0 {
                a += std::f32::consts::PI * 2.0;
            }
            p.slices.iter().position(|(s, e)| a >= *s && a < *e)
        });
        if hit != self.hover {
            self.hover = hit;
            changed = true;
        }
        changed
    }

    /// Full text of the hovered truncated label in a small box above it (below when there is no
    /// room), drawn onto the content canvas.
    fn draw_tooltip(&mut self, t: &Theme, light: bool, content_w: i32) {
        let Some(tip) = self.tip.and_then(|i| self.tips.get(i)).cloned() else { return };
        let px = t.s(7.0);
        let py = t.s(4.0);
        // word-wrap to the popup width: the window cannot grow for the tooltip
        let max_w = content_w - px * 2;
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in tip.text.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if line.is_empty() || self.content.measure_text(&candidate, tip.font).0 <= max_w {
                line = candidate;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
        }
        lines.push(line);
        let th = self.content.measure_text("X", tip.font).1;
        let tw = lines.iter().map(|l| self.content.measure_text(l, tip.font).0).max().unwrap_or(0);
        let w = (tw + px * 2).min(content_w);
        let h = th * lines.len() as i32 + py * 2;
        let gap = t.s(3.0);
        let x = tip.x.min(content_w - w).max(0);
        let y = if tip.y - h - gap >= 0 { tip.y - h - gap } else { tip.y + tip.h + gap };
        let bg = if light { Color::rgb(0xFF, 0xFF, 0xFF) } else { Color::rgb(0x2C, 0x2C, 0x2C) };
        let r = t.s(4.0) as f32;
        self.content.fill_round_rect(x, y, w, h, r, bg);
        self.content.stroke_round_rect_r(x, y, w, h, r, t.dim.alpha(0.5));
        for (i, l) in lines.iter().enumerate() {
            self.content.draw_text_clipped(l, x + px, y + py + th * i as i32, w - px * 2, tip.font, t.text);
        }
    }

    /// WM_PAINT of the DWM-backed window: put the last frame back.
    pub fn paint(&mut self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if self.backdrop != crate::backdrop::Mode::Layered {
                self.canvas.paint_dc(hdc);
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    pub fn render(&mut self, t: &Theme, light: bool, m: &MetricsData, first: bool) {
        let Some(kind) = self.kind else { return };
        if !self.visible {
            return;
        }
        self.light = light;
        let w = t.s(WIDTH_DIP);
        let pad = t.s(PAD_DIP);
        // the layered window gets no DWM shadow: a soft one is painted around the card instead
        let layered = self.native == crate::backdrop::Mode::Layered;
        let blur = t.s(SHADOW_DIP);
        let sh_dy = t.s(2.0);
        let sh = if layered { blur + sh_dy } else { 0 };
        if !layered {
            // system material <-> accent policy: only a new window takes the other one
            if crate::backdrop::mode_for(self.native, self.opacity) != self.backdrop {
                if let Some((hwnd, backdrop, native)) = create_window(self.hinstance, &self.class, self.native, self.opacity) {
                    unsafe {
                        let _ = DestroyWindow(self.hwnd);
                    }
                    (self.hwnd, self.backdrop, self.native) = (hwnd, backdrop, native);
                    self.applied = None;
                }
            }
            let key = (self.backdrop, !light, self.opacity);
            if self.applied != Some(key) {
                self.applied = Some(key);
                crate::backdrop::apply(self.hwnd, self.backdrop, !light, self.opacity);
            }
        }

        let shape = Some((kind, m.net_ifaces.len(), m.disks.len(), m.drives.len(), m.accessory_batteries.len()));
        if shape != self.shape {
            self.shape = shape;
            self.locked_h = 0;
        }
        // pass 1: content on a tall transparent canvas
        self.content.resize(w - pad * 2, t.s(900.0));
        self.content.clear();
        let copied = self.copy_progress();
        let p = analog::Palette::new(light, t.accent);
        // the theme with the body's ink: temperature colours and the like start from it
        let mut pt = t.clone();
        pt.text = p.ink;
        pt.dim = p.dim;
        let mut ui = Ui { c: &mut self.content, t: &pt, p, x: 0, w: w - pad * 2, y: 0, pie: None, tips: Vec::new(), hits: Vec::new(), icons: &mut self.icons, indent: 0, locks: &mut self.locks, frozen: &mut self.frozen, mouse: self.mouse, copied, day: self.day };
        match kind {
            Kind::Cpu | Kind::Mascot => draw_cpu(&mut ui, m),
            Kind::Mem => draw_mem(&mut ui, m),
            Kind::Gpu => draw_gpu(&mut ui, m),
            Kind::Net => draw_net(&mut ui, m),
            Kind::Disk => draw_disk(&mut ui, m),
            Kind::Battery => {
                self.accessory_page = self.accessory_page.min(accessory_page_count(m.accessory_batteries.len()) - 1);
                draw_battery(&mut ui, m, self.accessory_page);
            },
            Kind::Sensors => draw_sensors(&mut ui, m),
        }
        // layout cursor, not painted pixels: reserved (empty) rows count too
        let end_y = ui.y;
        // pie geometry from content coords to window coords
        self.pie = ui.pie.take().map(|mut p| {
            p.cx += (sh + pad) as f32;
            p.cy += (sh + pad) as f32;
            p
        });
        self.tips = std::mem::take(&mut ui.tips);
        self.hits = std::mem::take(&mut ui.hits);
        self.pad = sh + pad;
        if self.tip.map_or(false, |i| i >= self.tips.len()) {
            self.tip = None;
        }
        self.draw_tooltip(t, light, w - pad * 2);
        let content_h = end_y.max(self.content.used_height()).max(t.s(40.0));
        // never shrink while open; grow only if content really needs more room
        let h = (content_h + pad * 2).max(self.locked_h);
        self.locked_h = h;

        // pass 2: background + content
        self.canvas.resize(w + sh * 2, h + sh * 2);
        self.canvas.clear();
        let card = |a: u8| if light { Color::rgba(0xF9, 0xF9, 0xF9, a) } else { Color::rgba(0x20, 0x20, 0x20, a) };
        let bg = card(self.opacity.card_alpha());
        let r = t.s(RADIUS_DIP) as f32;
        let overlay = self.opacity.overlay();
        if self.backdrop == crate::backdrop::Mode::System && overlay > 0.0 {
            // the system material cannot be thickened: a theme fill over it does that
            self.canvas.fill_rect(0, 0, w, h, card((overlay * 255.0).round() as u8));
        }
        if layered {
            // the device: a soft shadow under it, the body, a screw in each corner
            let shadow = Color::rgba(0, 0, 0, if light { 46 } else { 110 });
            self.canvas.fill_shadow(sh, sh, w, h, r, blur as f32, sh_dy, shadow);
            let p = analog::Palette::new(light, t.accent);
            analog::body(&mut self.canvas, (sh, sh, w, h), r, &p, bg.a);
            let (inset, sr) = (t.s(9.0) as f32, t.s(3.5) as f32);
            for (cx, cy) in [(inset, inset), (w as f32 - inset, inset), (inset, h as f32 - inset), (w as f32 - inset, h as f32 - inset)] {
                analog::screw(&mut self.canvas, sh as f32 + cx, sh as f32 + cy, sr, &p);
            }
        }
        self.canvas.blit(&self.content, sh + pad, sh + pad);
        // Export only our rendered pixels; no desktop or other windows are captured.
        if let Some(dir) = std::env::var_os("WINDOWS_STATS_DEBUG_DUMP") {
            let name = match kind {
                Kind::Cpu | Kind::Mascot => "cpu",
                Kind::Gpu => "gpu",
                Kind::Mem => "mem",
                Kind::Disk => "disk",
                Kind::Net => "net",
                Kind::Battery => "battery",
                Kind::Sensors => "sensors",
            };
            let _ = self.canvas.save_bmp(&std::path::Path::new(&dir).join(format!("popup-{name}.bmp")));
        }

        // position: above (or below) the taskbar, centred on the clicked widget
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mon = unsafe {
            let hm = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(hm, &mut mi);
            mi.rcMonitor
        };
        let margin = t.s(8.0);
        let tray_vertical = self.tray.bottom - self.tray.top > self.tray.right - self.tray.left;
        let (x, y) = if tray_vertical {
            // taskbar at the left or right edge: beside it, centred on the clicked widget
            let cy = (self.anchor.top + self.anchor.bottom) / 2;
            let y = (cy - h / 2).clamp(mon.top + margin, (mon.bottom - margin - h).max(mon.top + margin));
            let x = if self.tray.left > mon.left + 10 { self.tray.left - w - margin } else { self.tray.right + margin };
            (x, y)
        } else {
            let cx = (self.anchor.left + self.anchor.right) / 2;
            let x = (cx - w / 2).clamp(mon.left + margin, (mon.right - margin - w).max(mon.left + margin));
            let y = if self.tray.top > mon.top + 10 { self.tray.top - h - margin } else { self.tray.bottom + margin };
            (x, y)
        };

        // opening: slide in from the taskbar's side (and fade in where the window is layered);
        // samples arriving meanwhile redraw it at the same point of the slide
        self.anim_to = (x - sh, y - sh);
        if first {
            self.stop_anim();
            if self.animate {
                let slide = t.s(crate::anim::PANEL_SLIDE_DIP);
                self.anim_from = if tray_vertical {
                    (if self.tray.left > mon.left + 10 { slide } else { -slide }, 0)
                } else {
                    (0, if self.tray.top > mon.top + 10 { slide } else { -slide })
                };
                self.anim = Some(Instant::now());
                unsafe {
                    SetTimer(self.hwnd, ANIM_TIMER, crate::anim::PANEL_FRAME_MS, None);
                }
            }
        }
        let (ax, ay, alpha) = self.anim_now();

        unsafe {
            let flags = if first { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
            let (x, y) = (ax, ay);
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w + sh * 2, h + sh * 2, flags);
            if layered {
                if let Err(e) = self.canvas.present_at_alpha(self.hwnd, x, y, alpha) {
                    crate::log!("popup UpdateLayeredWindow failed: {e}");
                }
            } else {
                let hdc = GetDC(self.hwnd);
                self.canvas.paint_dc(hdc);
                ReleaseDC(self.hwnd, hdc);
                // the Windows 11 transient backdrop brings the faint flyout shadow of its own;
                // the Windows 10 accent policy does not, so a faint one goes into the layered
                // window underneath
                if self.backdrop == crate::backdrop::Mode::Accent {
                    let halo = blur + sh_dy;
                    let shadow = Color::rgba(0, 0, 0, if light { 16 } else { 48 });
                    self.shadow_canvas.resize(w + halo * 2, h + halo * 2);
                    self.shadow_canvas.clear();
                    self.shadow_canvas.fill_shadow(halo, halo, w, h, r, blur as f32, sh_dy, shadow);
                    let _ = SetWindowPos(self.shadow, self.hwnd, x - halo, y - halo, w + halo * 2, h + halo * 2, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    if let Err(e) = self.shadow_canvas.present_at(self.shadow, x - halo, y - halo) {
                        crate::log!("shadow UpdateLayeredWindow failed: {e}");
                    }
                    self.anim_halo = Some(halo);
                } else {
                    let _ = ShowWindow(self.shadow, SW_HIDE);
                    self.anim_halo = None;
                }
            }
            if first {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }
}

// ---------------------------------------------------------------- layout helper

/// Width of the left column (LCD screen and keys) and the gap to the right one, in DIP.
const LEFT_DIP: f32 = 320.0;
const GAP_DIP: f32 = 18.0;
/// Height of the LCD screen in DIP.
const SCREEN_H_DIP: f32 = 118.0;
const FW_BOLD: i32 = 700;

/// What the LCD screen of a panel draws next to its big number.
enum Chart<'v> {
    /// one 0..1 series, oldest first
    One(&'v [f32]),
    /// two 0..1 series sharing a scale (download / upload, read / write) and the rate that
    /// scale stands for, shown above the chart
    Pair(&'v [f32], &'v [f32], String),
    /// a level (battery) as a wide meter
    Level(f32),
}

struct Ui<'a> {
    c: &'a mut Canvas,
    t: &'a Theme,
    p: analog::Palette,
    /// left edge and width of the column being laid out (see `split`)
    x: i32,
    w: i32,
    y: i32,
    pie: Option<PieGeom>,
    tips: Vec<Tip>,
    hits: Vec<Hit>,
    icons: &'a mut crate::procicon::IconCache,
    /// left offset of row labels (room for an icon in the process lists)
    indent: i32,
    locks: &'a mut Vec<Lock>,
    frozen: &'a mut Option<Vec<crate::metrics::processes::ProcInfo>>,
    /// mouse position in content coords, when over the popup
    mouse: Option<(i32, i32)>,
    /// text just copied and the flash progress 0..1
    copied: Option<(String, f32)>,
    /// show the last 24 hours (see `Popup::day`)
    day: bool,
}

fn upper(s: &str) -> String {
    crate::i18n::upper(s)
}

impl Ui<'_> {
    fn s(&self, dip: f32) -> i32 {
        self.t.s(dip)
    }

    fn font(&self, dip: f32, weight: i32) -> FontSpec {
        FontSpec { px: self.t.s(dip), weight, mono: false }
    }

    fn mono(&self, dip: f32, weight: i32) -> FontSpec {
        FontSpec::mono(self.t.s(dip), weight)
    }

    fn over(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.mouse.is_some_and(|(mx, my)| mx >= x && mx < x + w && my >= y && my < y + h)
    }

    /// Text clipped to `max_w` with an ellipsis; a clipped label is remembered so hovering it
    /// shows the full text.
    fn clipped(&mut self, text: &str, x: i32, y: i32, max_w: i32, font: FontSpec, c: Color) -> (i32, i32) {
        let (tw, th) = self.c.measure_text(text, font);
        if tw > max_w {
            self.tips.push(Tip { x, y, w: max_w.max(1), h: th, font, text: text.to_string() });
        }
        self.c.draw_text_clipped(text, x, y, max_w.max(1), font, c)
    }

    fn space(&mut self, dip: f32) {
        self.y += self.t.s(dip);
    }

    /// Lay out two columns side by side from the current line: the screen and its keys on the
    /// left, the readings on the right; continues below the taller one at full width.
    fn split(&mut self, left: impl FnOnce(&mut Self), right: impl FnOnce(&mut Self)) {
        let (x0, w0, top) = (self.x, self.w, self.y);
        let (lw, gap) = (self.s(LEFT_DIP).min(w0 / 2 + self.s(30.0)), self.s(GAP_DIP));
        self.w = lw;
        left(self);
        let left_end = self.y;
        self.x = x0 + lw + gap;
        self.w = w0 - lw - gap;
        self.y = top;
        right(self);
        let right_end = self.y;
        self.x = x0;
        self.w = w0;
        self.y = left_end.max(right_end);
    }

    /// Two equal columns for lists (interfaces, disks, accessories): items alternate.
    fn halves<T>(&mut self, items: &[T], mut draw: impl FnMut(&mut Self, &T)) {
        if items.len() < 2 {
            for it in items {
                draw(self, it);
            }
            return;
        }
        let (x0, w0, top) = (self.x, self.w, self.y);
        let gap = self.s(GAP_DIP);
        let half = (w0 - gap) / 2;
        let mut ends = [top, top];
        for (i, it) in items.iter().enumerate() {
            let col = i % 2;
            self.x = x0 + col as i32 * (half + gap);
            self.w = half;
            self.y = ends[col];
            draw(self, it);
            ends[col] = self.y;
        }
        self.x = x0;
        self.w = w0;
        self.y = ends[0].max(ends[1]);
    }

    /// LED, engraved title and a short line on the right ("İŞLEMCİ ... INTEL CORE 7 240H").
    fn header(&mut self, title: &str, meta: &str) {
        let f = self.mono(11.5, FW_BOLD);
        let title = upper(title);
        let (tw, th) = self.c.measure_text(&title, f);
        let r = self.s(3.5) as f32;
        analog::led(self.c, self.x as f32 + r + 1.0, self.y as f32 + th as f32 / 2.0, r, true, &self.p);
        let tx = self.x + self.s(14.0);
        self.c.draw_text(&title, tx, self.y, f, self.p.ink);
        if !meta.is_empty() {
            let mf = self.mono(9.5, FW_NORMAL);
            let meta = upper(meta);
            let (mw, mh) = self.c.measure_text(&meta, mf);
            let max = self.x + self.w - (tx + tw + self.s(18.0));
            let w = mw.min(max);
            self.clipped(&meta, self.x + self.w - w, self.y + (th - mh) / 2, max, mf, self.p.dim);
        }
        self.y += th + self.s(12.0);
    }

    /// Small engraved caption above a group, with an optional note on the right.
    fn caption(&mut self, name: &str, right: &str) {
        self.space(10.0);
        let f = self.mono(9.0, FW_SEMIBOLD);
        let (_, h) = self.c.measure_text("X", f);
        let note = upper(right);
        let rw = if note.is_empty() { 0 } else { self.c.measure_text(&note, f).0 };
        if rw > 0 {
            self.c.draw_text(&note, self.x + self.w - rw, self.y, f, self.p.faint);
        }
        let max = self.w - rw - self.s(10.0);
        self.clipped(&upper(name), self.x, self.y, max, f, self.p.dim);
        self.y += h + self.s(7.0);
    }

    fn section(&mut self, name: &str) {
        self.caption(name, "");
    }

    /// Engraved divider.
    fn hair(&mut self) {
        self.space(4.0);
        analog::hair(self.c, self.x, self.y, self.w, self.s(2.0), &self.p);
        self.space(10.0);
    }

    /// The LCD screen: a caption, the value large in dot glyphs and up to two short lines on
    /// the left, the chart on the right.
    fn screen(&mut self, label: &str, big: &str, sub: &[String], chart: Chart) {
        let (x, y, w, h) = (self.x, self.y, self.w, self.s(SCREEN_H_DIP));
        let ring = self.s(3.0);
        analog::well(self.c, x, y, w, h, self.s(11.0) as f32, &self.p);
        let (gx, gy, gw, gh) = (x + ring, y + ring, w - ring * 2, h - ring * 2);
        analog::glass(self.c, gx, gy, gw, gh, self.s(8.0) as f32);
        let left = self.s(104.0);
        let (lx, mut ly) = (gx + self.s(10.0), gy + self.s(9.0));
        let lf = self.mono(9.5, FW_NORMAL);
        let lcd = self.p.lcd_text;
        let (_, lh) = self.c.draw_text_clipped(&upper(label), lx, ly, left - self.s(14.0), lf, lcd.alpha(0.9));
        ly += lh + self.s(8.0);
        // the largest dot pitch at which the number fits beside the chart
        let avail = left - self.s(16.0);
        let mut pitch = self.s(5.0);
        while pitch > 2 && analog::dot_width(big, pitch) > avail {
            pitch -= 1;
        }
        analog::dot_text(self.c, big, lx, ly, pitch, &self.p);
        ly += 7 * pitch + self.s(9.0);
        let sf = self.mono(8.5, FW_NORMAL);
        for line in sub.iter().take(2) {
            let (_, sh) = self.c.draw_text_clipped(&upper(line), lx, ly, left - self.s(14.0), sf, lcd.alpha(0.6));
            ly += sh + self.s(2.0);
        }
        // whole cells only, the grid flush with the right and bottom margins
        let pitch = self.s(4.0);
        let margin = self.s(9.0);
        // a pair's scale sits right-aligned above its chart
        let mut top = margin;
        if let Chart::Pair(_, _, scale) = &chart {
            if !scale.is_empty() {
                let note = upper(scale);
                let (nw, nh) = self.c.measure_text(&note, sf);
                self.c.draw_text(&note, gx + gw - margin - nw, gy + self.s(7.0), sf, lcd.alpha(0.6));
                top = self.s(7.0) + nh + self.s(4.0);
            }
        }
        let (cw, ch) = ((gw - left - margin) / pitch * pitch, (gh - top - margin) / pitch * pitch);
        let (cx, cy) = (gx + gw - margin - cw, gy + gh - margin - ch);
        match chart {
            Chart::One(v) => analog::dot_chart(self.c, (cx, cy, cw, ch), pitch, v, &self.p),
            Chart::Pair(a, b, _) => analog::dot_pair(self.c, (cx, cy, cw, ch), pitch, a, b, &self.p),
            Chart::Level(f) => {
                let mh = (self.s(28.0) / pitch * pitch).max(pitch);
                analog::dot_meter(self.c, (cx, cy + (ch - mh) / 2, cw, mh), pitch, f, &self.p)
            }
        }
        self.y += h + self.s(12.0);
    }

    /// One physical key; returns its width. `led` lights the LED in front of the label.
    fn key(&mut self, label: &str, x: i32, pressed: bool, action: Option<Action>) -> i32 {
        let f = self.font(10.5, FW_BOLD);
        let label = upper(label);
        let (tw, th) = self.c.measure_text(&label, f);
        let led = if pressed { self.s(11.0) } else { 0 };
        let (w, h) = (tw + led + self.s(22.0), self.s(26.0));
        let hover = action.is_some() && self.over(x, self.y, w, h);
        let (ink, dy) = analog::key(self.c, (x, self.y, w, h), self.s(6.0) as f32, pressed, hover, &self.p);
        let tx = x + self.s(11.0) + led;
        if pressed {
            let r = self.s(2.5) as f32;
            analog::led(self.c, (x + self.s(11.0)) as f32 + r, (self.y + dy + h / 2) as f32, r, true, &self.p);
        }
        self.c.draw_text(&label, tx, self.y + dy + (h - th) / 2, f, ink);
        if let Some(a) = action {
            self.hits.push(Hit { x, y: self.y, w, h, action: a });
        }
        w
    }

    /// The "Now | Last 24 hours" keys under the screen (when there is a history), and on the
    /// right a legend or the speaker grille. Legend entries with an action switch a series.
    fn keys(&mut self, history: bool, legend: &[(String, Color, bool, Option<Action>)]) -> bool {
        let top = self.y;
        let h = self.s(26.0);
        let mut x = self.x;
        if history {
            x += self.key(&t("popup.now"), x, !self.day, Some(Action::Range(false))) + self.s(7.0);
            x += self.key(&t("popup.last_24h"), x, self.day, Some(Action::Range(true))) + self.s(7.0);
        }
        if legend.is_empty() {
            let gw = self.s(60.0);
            if self.x + self.w - gw > x + self.s(10.0) {
                analog::grille(self.c, self.x + self.w - gw, top + (h - self.s(14.0)) / 2 + self.s(2.0), gw, self.s(14.0), self.s(5.0), &self.p);
            }
        } else {
            let f = self.mono(9.0, FW_NORMAL);
            let sq = self.s(8.0);
            let gap = self.s(14.0);
            let widths: Vec<i32> = legend.iter().map(|(l, ..)| self.c.measure_text(&upper(l), f).0 + sq + self.s(6.0)).collect();
            let total: i32 = widths.iter().sum::<i32>() + gap * (legend.len() as i32 - 1);
            let mut lx = (self.x + self.w - total).max(x + self.s(6.0));
            let (_, th) = self.c.measure_text("X", f);
            let ty = top + (h - th) / 2 + self.s(2.0);
            for ((label, col, on, action), w) in legend.iter().zip(widths) {
                let a = if *on { 1.0 } else { 0.3 };
                self.c.fill_round_rect(lx, ty + (th - sq) / 2, sq, sq, self.s(2.0) as f32, col.alpha(a));
                self.c.draw_text(&upper(label), lx + sq + self.s(6.0), ty, f, self.p.dim.alpha(if *on { 1.0 } else { 0.55 }));
                if let Some(act) = action {
                    self.hits.push(Hit { x: lx, y: top, w, h, action: act.clone() });
                }
                lx += w + gap;
            }
        }
        self.y = top + h + self.s(14.0);
        history && self.day
    }

    /// Readings in two columns: an engraved label over the value.
    fn read(&mut self, items: &[(String, String, Color)]) {
        let gap = self.s(14.0);
        let col_w = (self.w - gap) / 2;
        let (lf, vf) = (self.mono(8.5, FW_SEMIBOLD), self.font(14.0, FW_SEMIBOLD));
        let (_, lh) = self.c.measure_text("X", lf);
        let (_, vh) = self.c.measure_text("X", vf);
        for pair in items.chunks(2) {
            for (j, (label, value, col)) in pair.iter().enumerate() {
                let x = self.x + j as i32 * (col_w + gap);
                self.clipped(&upper(label), x, self.y, col_w, lf, self.p.dim);
                self.clipped(value, x, self.y + lh + self.s(4.0), col_w, vf, *col);
            }
            self.y += lh + vh + self.s(14.0);
        }
        self.y -= self.s(4.0);
    }

    fn row(&mut self, label: &str, value: &str) {
        self.row_colored(label, value, self.p.ink);
    }

    fn row_colored(&mut self, label: &str, value: &str, color: Color) {
        self.row_lv(label, value, self.p.dim, color);
    }

    /// Label on the left, value on the right in the mono face.
    fn row_lv(&mut self, label: &str, value: &str, label_color: Color, color: Color) {
        let (f, vf) = (self.font(11.0, FW_NORMAL), self.mono(10.5, FW_NORMAL));
        let (vw, vh) = self.c.measure_text(value, vf);
        let (_, lh) = self.c.measure_text("X", f);
        let h = lh.max(vh);
        self.clipped(label, self.x + self.indent, self.y, self.w - self.indent - vw - self.s(8.0), f, label_color);
        self.c.draw_text(value, self.x + self.w - vw, self.y + (h - vh) / 2, vf, color);
        self.y += h + self.s(4.0);
    }

    /// Process row: name, an optional small dim tag in front of the value, the value.
    fn proc_row(&mut self, label: &str, tag: Option<&str>, value: &str) {
        let (f, vf) = (self.font(11.5, FW_NORMAL), self.mono(10.5, FW_NORMAL));
        let (vw, vh) = self.c.measure_text(value, vf);
        let (_, h) = self.c.measure_text("X", f);
        let mut right = self.x + self.w - vw - self.s(8.0);
        if let Some(tag) = tag {
            let ft = self.mono(8.5, FW_NORMAL);
            let (tw, th) = self.c.measure_text(tag, ft);
            right -= tw;
            self.c.draw_text(tag, right, self.y + (h - th) / 2, ft, self.p.faint);
            right -= self.s(6.0);
        }
        self.clipped(label, self.x + self.indent, self.y, right - self.x - self.indent, f, self.p.ink);
        self.c.draw_text(value, self.x + self.w - vw, self.y + (h - vh) / 2, vf, self.p.ink);
        self.y += h + self.s(3.0);
    }

    /// Dim mono line of segments joined with `sep`; a segment with a copy text is a click-to-copy
    /// target with its own hit and a "Copy" tooltip.
    fn info_row(&mut self, segs: &[(String, Option<String>)], sep: &str, color: Color) {
        let f = self.mono(9.0, FW_NORMAL);
        let h = self.c.measure_text("X", f).1;
        let mut x = self.x + self.indent;
        let ft = self.font(9.5, FW_NORMAL);
        let end = self.x + self.w;
        for (i, (text, copy)) in segs.iter().enumerate() {
            if i > 0 {
                let (w, _) = self.c.draw_text(sep, x, self.y, f, color);
                x += w;
            }
            let flash = match (&self.copied, copy) {
                (Some((ct, p)), Some(c)) if ct == c => Some(*p),
                _ => None,
            };
            let mut col = color;
            if let Some(p) = flash {
                // accent glow behind the text that fades out
                let (tw, _) = self.c.measure_text(text, f);
                let pad = self.s(3.0);
                self.c.fill_round_rect(x - pad, self.y, tw + pad * 2, h, pad as f32, self.p.cell.alpha(0.4 * (1.0 - p)));
                col = self.p.ink;
            }
            let (w, _) = self.c.draw_text_clipped(text, x, self.y, (end - x).max(1), f, col);
            if let Some(c) = copy {
                self.hits.push(Hit { x, y: self.y, w, h, action: Action::Copy(c.clone()) });
                let tip = if flash.is_some() { t("popup.copied") } else { t("popup.copy") };
                self.tips.push(Tip { x, y: self.y, w, h, font: ft, text: tip });
            }
            x += w;
            if x >= end {
                break;
            }
        }
        self.y += h + self.s(3.0);
    }

    /// Make the rows drawn since `from_y` react to a click.
    fn clickable(&mut self, from_y: i32, action: Action) {
        self.hits.push(Hit { x: self.x, y: from_y, w: self.w, h: self.y - from_y, action });
    }

    /// Text colour for a row that can be switched off: full when on, faded when off.
    fn on_off(&self, base: Color, on: bool) -> Color {
        if on {
            base
        } else {
            base.alpha(0.45)
        }
    }

    /// A small LCD meter in its bevelled ring.
    fn mini_meter(&mut self, x: i32, y: i32, w: i32, frac: f32) -> i32 {
        let pitch = self.s(3.0);
        let ring = self.s(2.0);
        let inner_w = (w - ring * 2 - self.s(8.0)) / pitch * pitch;
        let h = pitch * 2 + ring * 2 + self.s(6.0);
        analog::well(self.c, x, y, w, h, self.s(6.0) as f32, &self.p);
        analog::glass(self.c, x + ring, y + ring, w - ring * 2, h - ring * 2, self.s(4.0) as f32);
        analog::dot_meter(self.c, (x + ring + self.s(4.0), y + ring + self.s(3.0), inner_w, pitch * 2), pitch, frac, &self.p);
        h
    }

    /// List row: name over a short mono line on the left, a meter and the value on the right.
    fn meter_row(&mut self, name: &str, sub: &str, frac: Option<f32>, value: &str, color: Color) {
        let (nf, sf, vf) = (self.font(11.5, FW_SEMIBOLD), self.mono(8.5, FW_NORMAL), self.mono(10.5, FW_NORMAL));
        let (_, nh) = self.c.measure_text("X", nf);
        let (_, sh) = self.c.measure_text("X", sf);
        let h = nh + if sub.is_empty() { 0 } else { sh + self.s(2.0) };
        let (vw, vh) = self.c.measure_text(value, vf);
        let mut right = self.x + self.w - vw;
        self.c.draw_text(value, right, self.y + (h - vh) / 2, vf, color);
        if let Some(f) = frac {
            let mw = self.s(96.0).min(self.w / 3);
            right -= mw + self.s(10.0);
            let mh = self.s(14.0);
            self.mini_meter(right, self.y + (h - mh) / 2, mw, f);
        }
        let max = right - self.x - self.indent - self.s(10.0);
        self.clipped(name, self.x + self.indent, self.y, max, nf, self.p.ink);
        if !sub.is_empty() {
            self.clipped(&upper(sub), self.x + self.indent, self.y + nh + self.s(2.0), max, sf, self.p.dim);
        }
        self.y += h + self.s(8.0);
    }

    /// Shares of a whole (where the memory goes): one LCD bar across, then a legend with the
    /// amounts; hovering a run of the bar names it.
    fn stack(&mut self, parts: &[(String, u64, Color, bool)], total: u64) {
        if total == 0 {
            return;
        }
        let (x, w) = (self.x, self.w);
        let pitch = self.s(4.0);
        let ring = self.s(3.0);
        let h = pitch * 3 + ring * 2 + self.s(10.0);
        analog::well(self.c, x, self.y, w, h, self.s(9.0) as f32, &self.p);
        analog::glass(self.c, x + ring, self.y + ring, w - ring * 2, h - ring * 2, self.s(6.0) as f32);
        let inner = (w - ring * 2 - self.s(16.0)) / pitch * pitch;
        let (bx, by) = (x + ring + self.s(8.0), self.y + ring + self.s(5.0));
        let shares: Vec<(f32, Color, bool)> = parts.iter().map(|(_, v, c, g)| (*v as f32 / total as f32, *c, *g)).collect();
        // the last part is what is left: drawn unlit
        let lit = &shares[..shares.len().saturating_sub(1)];
        analog::dot_stack(self.c, (bx, by, inner, pitch * 3), pitch, lit, &self.p);
        let tf9 = self.font(9.5, FW_NORMAL);
        let mut acc = 0.0f32;
        for (i, (label, v, ..)) in parts.iter().enumerate() {
            let share = shares[i].0;
            let (x0, x1) = ((acc * inner as f32) as i32, ((acc + share) * inner as f32) as i32);
            acc += share;
            if x1 > x0 {
                let pctv = (share * 100.0).round() as i32;
                self.tips.push(Tip { x: bx + x0, y: by, w: x1 - x0, h: pitch * 3, font: tf9, text: format!("{label}: {} ({})", format_bytes(*v), crate::i18n::percent(&pctv.to_string())) });
            }
        }
        self.y += h + self.s(9.0);
        // legend: square, caps name, amount
        let f = self.mono(8.5, FW_NORMAL);
        let sq = self.s(8.0);
        let (_, th) = self.c.measure_text("X", f);
        let mut lx = x;
        for (i, (label, v, col, _)) in parts.iter().enumerate() {
            let text = format!("{} {}", upper(label), format_bytes(*v));
            let (tw, _) = self.c.measure_text(&text, f);
            if lx + sq + self.s(6.0) + tw > x + w && lx > x {
                lx = x;
                self.y += th + self.s(6.0);
            }
            let c = if i + 1 == parts.len() { self.p.cell.alpha(0.25) } else { *col };
            self.c.fill_round_rect(lx, self.y + (th - sq) / 2, sq, sq, self.s(2.0) as f32, c);
            self.c.draw_text(&text, lx + sq + self.s(6.0), self.y, f, self.p.dim);
            lx += sq + self.s(6.0) + tw + self.s(18.0);
        }
        self.y += th + self.s(4.0);
    }

    /// Per-core LED columns across the panel; E-cores and the second thread of an SMT core
    /// burn dimmer, a gap parts P- and E-cores. Hovering a column names the core.
    fn cores(&mut self, cores: &[f32], classes: &[u8], breaks_at: &[bool], smt: &[bool], ids: &[u16]) {
        let n = cores.len().max(1) as i32;
        let (x, w) = (self.x, self.w);
        let ring = self.s(3.0);
        let h = self.s(44.0);
        analog::well(self.c, x, self.y, w, h, self.s(10.0) as f32, &self.p);
        analog::glass(self.c, x + ring, self.y + ring, w - ring * 2, h - ring * 2, self.s(7.0) as f32);
        let pitch = self.s(4.0);
        let rows = (h - ring * 2 - self.s(10.0)) / pitch;
        let top = self.y + ring + self.s(5.0);
        let breaks = if self.t.split_pe { breaks_at.iter().filter(|b| **b).count() as i32 } else { 0 };
        let avail = w - ring * 2 - self.s(16.0) - breaks * pitch * 2;
        // whole cells per core plus one empty column between cores
        let per = (avail / n / pitch).max(2);
        let cw = per - 1;
        let total = per * n * pitch - pitch + breaks * pitch * 2;
        let mut cx = x + (w - total) / 2;
        let top_class = classes.iter().cloned().max().unwrap_or(0);
        let hybrid = classes.iter().any(|c| *c != top_class);
        let f = self.font(9.5, FW_NORMAL);
        for (i, v) in cores.iter().enumerate() {
            if self.t.split_pe && breaks_at.get(i).cloned().unwrap_or(false) {
                cx += pitch * 2;
            }
            let class = classes.get(i).cloned().unwrap_or(top_class);
            let is_smt = smt.get(i).cloned().unwrap_or(false);
            let dim = class != top_class || is_smt;
            let lit = if *v <= 0.0 { 1 } else { ((v.min(1.0) * rows as f32).round() as i32).max(1) };
            for c in 0..cw {
                for r in 0..rows {
                    let (px, py) = (cx + c * pitch, top + (rows - 1 - r) * pitch);
                    if r < lit {
                        let col = self.p.cell_at(lit - 1 - r);
                        analog::cell(self.c, px, py, pitch, if dim { col.alpha(0.6) } else { col }, !dim);
                    } else {
                        analog::cell(self.c, px, py, pitch, self.p.cell_off(), false);
                    }
                }
            }
            let id = ids.get(i).map(|d| d.to_string()).unwrap_or_else(|| i.to_string());
            let mut name = tf("popup.cpu_n", &[("n", &id)]);
            let mut tags: Vec<&str> = Vec::new();
            if hybrid {
                tags.push(if class == top_class { "P" } else { "E" });
            }
            if is_smt {
                tags.push("SMT");
            }
            if !tags.is_empty() {
                name = format!("{name} ({})", tags.join(", "));
            }
            self.tips.push(Tip { x: cx, y: top, w: cw * pitch, h: rows * pitch, font: f, text: format!("{name}: {}", pct(*v)) });
            cx += per * pitch;
        }
        self.y += h + self.s(4.0);
    }

    /// Process list; always takes the room of `n` rows so the popup height stays stable. Local
    /// lists get the executable's icon in front of the name; a click pins the row and turns the
    /// icon into a kill button (remote machines only send names).
    fn processes(&mut self, list: &[crate::metrics::processes::ProcInfo], mode: ProcMode, n: usize, local: bool) {
        let text_h = self.c.measure_text("X", self.font(11.5, FW_NORMAL)).1;
        let icon = if local { self.s(16.0) } else { 0 };
        let gap = self.s(5.0).max(icon + self.s(9.0) - text_h);
        let row_h = text_h + gap;
        let inset = self.s(1.0);
        if !local {
            self.locks.clear();
        }
        // while the mouse is over the list its rows stay where they are (values still update)
        let list_top = self.y - gap / 2;
        let over_list = local && self.over(self.x, list_top, self.w, row_h * n as i32);
        let shown: Vec<crate::metrics::processes::ProcInfo> = if over_list {
            let mut shown = self.frozen.clone().unwrap_or_else(|| list.to_vec());
            for p in shown.iter_mut() {
                if let Some(q) = list.iter().find(|q| q.pid == p.pid) {
                    *p = q.clone();
                }
            }
            *self.frozen = Some(shown.clone());
            shown
        } else {
            *self.frozen = None;
            list.to_vec()
        };
        let list = &shown[..];
        let pinned: Vec<u32> = self.locks.iter().map(|l| l.snap.pid).collect();
        if local {
            let alive: Vec<u32> = list.iter().map(|p| p.pid).chain(pinned.iter().cloned()).collect();
            self.icons.retain_pids(&alive);
        }
        if list.is_empty() && self.locks.is_empty() {
            let f = self.font(10.5, FW_NORMAL);
            let text = match mode {
                ProcMode::Io => t("popup.nothing_io"),
                ProcMode::Gpu => t("popup.nothing_gpu"),
                _ => t("popup.collecting"),
            };
            self.clipped(&text, self.x, self.y, self.w, f, self.p.dim);
            self.y += row_h * n as i32 - (gap - self.s(3.0));
            return;
        }
        let mut rest = list.iter().filter(|p| !pinned.contains(&p.pid));
        for row in 0..n {
            let lock = self.locks.iter().position(|l| l.row == row);
            let p = match lock {
                Some(li) => {
                    // fresh values while the process is still listed, else the last known ones
                    if let Some(p) = list.iter().find(|p| p.pid == self.locks[li].snap.pid) {
                        self.locks[li].snap = p.clone();
                    }
                    self.locks[li].snap.clone()
                }
                None => match rest.next() {
                    Some(p) => p.clone(),
                    None => {
                        self.y += row_h;
                        continue;
                    }
                },
            };
            let top = self.y - gap / 2;
            if row > 0 {
                // dotted separator between rows
                let step = self.s(4.0);
                let mut dx = self.x + icon + inset * 2 + self.s(4.0);
                while dx < self.x + self.w {
                    self.c.fill_rect(dx, top, self.s(1.0), self.s(1.0), self.p.faint.alpha(0.6));
                    dx += step;
                }
            }
            let locked = lock.is_some();
            let hovered = local && self.over(self.x, top, self.w, row_h);
            if locked || hovered {
                let bg = self.p.ink.alpha(if locked { 0.10 } else { 0.05 });
                self.c.fill_round_rect(self.x - self.s(3.0), top, self.w + self.s(6.0), row_h, self.s(4.0) as f32, bg);
            }
            if icon > 0 {
                let iy = self.y + (text_h - icon) / 2;
                let box_w = inset * 2 + icon;
                if locked && self.icons.can_kill(p.pid) {
                    // kill button in place of the icon
                    let over = self.over(self.x, iy, box_w, icon);
                    let col = if over { Color::rgb(0xE5, 0x48, 0x48) } else { self.p.ink.alpha(0.75) };
                    let (cx, cy) = ((self.x + inset + icon / 2) as f32, (iy + icon / 2) as f32);
                    let r = icon as f32 * 0.24;
                    let lw = (self.t.scale * 1.5).max(1.0);
                    self.c.draw_line(cx - r, cy - r, cx + r, cy + r, lw, col);
                    self.c.draw_line(cx - r, cy + r, cx + r, cy - r, lw, col);
                    let f = self.font(9.5, FW_NORMAL);
                    self.tips.push(Tip { x: self.x, y: iy, w: box_w, h: icon, font: f, text: t("popup.kill_process") });
                    self.hits.push(Hit { x: self.x, y: iy, w: box_w, h: icon, action: Action::KillProc(p.pid) });
                } else if let Some(img) = self.icons.get(p.pid, icon) {
                    let (w, h, px) = (img.w, img.h, img.px.clone());
                    self.c.draw_image(&px, w, h, self.x + inset, iy, icon, icon);
                } else {
                    // no icon (system processes): a small key cap with the first letter keeps the column
                    self.c.fill_round_rect(self.x + inset, iy, icon, icon, self.s(4.0) as f32, self.p.dim.alpha(0.35));
                    let letter: String = p.name.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_default();
                    let lf = self.font(8.5, FW_BOLD);
                    let (lw, lh) = self.c.measure_text(&letter, lf);
                    self.c.draw_text(&letter, self.x + inset + (icon - lw) / 2, iy + (icon - lh) / 2, lf, self.p.body);
                }
                self.indent = box_w + self.s(7.0);
            }
            let value = match mode {
                ProcMode::Cpu => crate::util::format_pct1(p.cpu),
                ProcMode::Mem => format_bytes(p.mem),
                ProcMode::Io => format_bytes_rate(p.io),
                // "12.3% · 340 MB"
                ProcMode::Gpu if p.vram > 0 => format!("{} \u{00B7} {}", crate::util::format_pct1(p.gpu), format_bytes(p.vram)),
                ProcMode::Gpu => crate::util::format_pct1(p.gpu),
            };
            // a 32-bit process on 64-bit Windows is marked; local only (agents do not report it)
            let tag = if local && self.icons.is_32bit(p.pid) { Some(t("popup.bits32")) } else { None };
            self.proc_row(&p.name, tag.as_deref(), &value);
            // proc_row steps by the text height alone; rows here are taller to fit the icons
            self.y = top + gap / 2 + row_h;
            self.indent = 0;
            if local {
                self.hits.push(Hit { x: self.x, y: top, w: self.w, h: row_h, action: Action::LockProc(row, p) });
            }
        }
        // the extra air between icon rows is not wanted below the last one
        self.y -= gap - self.s(3.0);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ProcMode {
    Cpu,
    Mem,
    Io,
    Gpu,
}

/// "1 Gbit/s", "2.5 Gbit/s", "100 Mbit/s"
fn link_speed(bps: u64) -> String {
    let g = bps as f64 / 1e9;
    if g >= 1.0 {
        if (g - g.round()).abs() < 0.05 {
            format!("{} Gbit/s", g.round())
        } else {
            format!("{g:.1} Gbit/s")
        }
    } else if bps >= 1_000_000 {
        format!("{} Mbit/s", bps / 1_000_000)
    } else {
        format!("{} kbit/s", bps / 1000)
    }
}

use crate::widgets::temp_color;

/// Columns of the screen chart: one value per column, so the 24-hour view gets as many buckets.
fn chart_columns(ui: &Ui) -> usize {
    let w = ui.s(LEFT_DIP) - ui.s(6.0) - ui.s(104.0) - ui.s(10.0);
    (w / ui.s(4.0)).max(12) as usize
}

/// The last 24 hours from the minute history: the highest value per bucket (0 where nothing
/// was recorded, the PC was off).
fn day_values(ui: &Ui, m: &MetricsData, value: impl Fn(&crate::history::Minute) -> Option<f32>) -> Vec<f32> {
    crate::history::buckets(&m.history, crate::update::now_secs(), chart_columns(ui), value)
}

/// "Peak  87% · 14:20" under the keys in the 24-hour view.
fn day_peak(ui: &mut Ui, m: &MetricsData, label: &str, value: impl Fn(&crate::history::Minute) -> Option<f32>, show: impl Fn(f32) -> String) {
    if let Some((v, at)) = crate::history::peak(&m.history, crate::update::now_secs(), value) {
        ui.row(label, &format!("{} \u{00B7} {}", show(v), crate::aiwatch::when(at)));
    }
}

/// Two rates on one scale: each divided by the larger maximum (at least `floor`).
fn scale_pair(a: &[f32], b: &[f32], floor: f32) -> (Vec<f32>, Vec<f32>, f32) {
    let max = a.iter().chain(b.iter()).cloned().fold(floor, f32::max);
    (a.iter().map(|v| v / max).collect(), b.iter().map(|v| v / max).collect(), max)
}

/// "24 KB/s" -> ("24", "KB/s"): the number for the dot glyphs, the unit for the line under it.
fn split_unit(s: &str) -> (String, String) {
    match s.split_once(' ') {
        Some((n, u)) => (n.to_string(), u.to_string()),
        None => (s.to_string(), String::new()),
    }
}

fn pct(v: f32) -> String {
    crate::util::format_pct(v)
}

// ---------------------------------------------------------------- modules

/// "3.9 GHz" or "800 MHz".
fn clock_text(mhz: u32) -> String {
    if mhz >= 1000 {
        format!("{} GHz", crate::util::format_decimal(mhz as f64 / 1000.0, 1))
    } else {
        format!("{mhz} MHz")
    }
}

/// "31% · 3.9 GHz" when the clock is known.
fn with_clock(value: String, mhz: Option<u32>) -> String {
    match mhz {
        Some(m) => format!("{value} · {}", clock_text(m)),
        None => value,
    }
}

fn draw_cpu(ui: &mut Ui, m: &MetricsData) {
    let clock = m.cpu_clock(None).map(clock_text).unwrap_or_default();
    let meta = if clock.is_empty() { m.cpu_name.clone() } else { format!("{} \u{00B7} {clock}", m.cpu_name) };
    ui.header(&t("popup.cpu"), &meta);
    let history = m.history.len() >= 2;
    let day = ui.day && history;
    let series: Vec<f32> = if day { day_values(ui, m, |x| Some(x.cpu)) } else { m.cpu_history.iter().cloned().collect() };
    let ink = ui.p.ink;
    ui.split(
        |ui| {
            let sub = if day { t("popup.last_24h") } else { String::new() };
            ui.screen(&t("popup.load"), &pct(m.cpu_total), &[sub], Chart::One(&series));
            if ui.keys(history, &[]) {
                day_peak(ui, m, &t("popup.peak"), |x| Some(x.cpu), pct);
            }
        },
        |ui| {
            let mut items = vec![(t("popup.system"), pct(m.cpu_system), ink), (t("popup.user"), pct(m.cpu_user), ink)];
            if m.cpu_hybrid() {
                // load and current clock per core class
                let (pn, en, pl, el) = m.cpu_pe();
                let top = m.cpu_classes.iter().cloned().max().unwrap_or(0);
                let low = m.cpu_classes.iter().cloned().min().unwrap_or(0);
                items.push((tf("popup.p_cores", &[("n", &pn.to_string())]), with_clock(pct(pl), m.cpu_clock(Some(top))), ink));
                items.push((tf("popup.e_cores", &[("n", &en.to_string())]), with_clock(pct(el), m.cpu_clock(Some(low))), ink));
            }
            if let Some(tc) = m.cpu_temp {
                items.push((t("popup.temperature"), format!("{tc:.0} \u{00B0}C"), temp_color(ui.t, tc)));
            }
            if m.cpu_sockets > 1 {
                items.push((t("popup.sockets"), m.cpu_sockets.to_string(), ink));
            }
            ui.read(&items);
            ui.hair();
            ui.processes(&m.top_cpu, ProcMode::Cpu, m.top_n, true);
        },
    );
    let sockets = if m.cpu_sockets > 1 { tf("popup.sockets_suffix", &[("n", &m.cpu_sockets.to_string())]) } else { String::new() };
    let caption = if m.cpu_hybrid() {
        let (pn, en, ..) = m.cpu_pe();
        tf("popup.cores_pe", &[("p", &pn.to_string()), ("e", &en.to_string()), ("sockets", &sockets)])
    } else {
        tf("popup.cores", &[("n", &m.cpu_cores.len().to_string()), ("sockets", &sockets)])
    };
    ui.caption(&caption, "");
    let breaks = m.cpu_breaks();
    ui.cores(&m.cpu_cores, &m.cpu_classes, &breaks, &m.cpu_smt, &m.cpu_ids);
    // unexpected restarts in the last 30 days, when there were any; a click opens Reliability Monitor
    if let Some(list) = m.stability.as_ref().filter(|l| !l.is_empty()) {
        ui.section(&t("stability.section"));
        let start = ui.y;
        let blue = list.iter().filter(|s| s.stop != 0).count();
        let count = if blue > 0 { tf("stability.restarts_value", &[("n", &list.len().to_string()), ("b", &blue.to_string())]) } else { list.len().to_string() };
        let last = list[0];
        let what = if last.stop != 0 { format!("0x{:X}", last.stop) } else { t("stability.no_stop_short") };
        let when = format!("{} \u{00B7} {what}", crate::aiwatch::when(last.at));
        ui.split(|ui| ui.row(&t("stability.restarts"), &count), |ui| ui.row(&t("stability.last"), &when));
        let dim = ui.p.dim;
        ui.info_row(&[(t("stability.open"), None)], "", dim);
        ui.clickable(start, Action::Reliability);
    }
}

/// Filler text firmware puts into empty SMBIOS strings.
fn smbios_placeholder(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.is_empty() || l == "unknown" || l == "not specified" || l == "undefined" || l == "none" || l.starts_with("0000") || l.contains("manufacturer") || l == "n/a"
}

fn draw_mem(ui: &mut Ui, m: &MetricsData) {
    let total = tf("popup.total", &[("size", &format_bytes(m.mem.total))]);
    let mut line = match &m.mem_summary {
        Some(s) => format!("{total} · {s}"),
        None => total,
    };
    if let Some(n) = m.mem_channels {
        line.push_str(&format!(" · {}", tf("popup.channels", &[("n", &n.to_string())])));
    }
    ui.header(&t("popup.memory"), &line);
    let history = m.history.len() >= 2;
    let day = ui.day && history;
    let series: Vec<f32> = if day { day_values(ui, m, |x| Some(x.mem)) } else { m.mem_history.iter().cloned().collect() };
    let ink = ui.p.ink;
    ui.split(
        |ui| {
            let sub = if day { t("popup.last_24h") } else { format!("{} / {}", format_bytes(m.mem.used), format_bytes(m.mem.total)) };
            ui.screen(&t("popup.used"), &pct(m.mem.pct), &[sub], Chart::One(&series));
            if ui.keys(history, &[]) {
                day_peak(ui, m, &t("popup.peak"), |x| Some(x.mem), pct);
            }
        },
        |ui| {
            let mut items = vec![
                (t("popup.used"), format_bytes(m.mem.used), ink),
                (t("popup.free"), format_bytes(m.mem.total.saturating_sub(m.mem.used)), ink),
                (t("popup.committed"), format!("{} / {}", format_bytes(m.mem.commit_used), format_bytes(m.mem.commit_total)), ink),
            ];
            if m.mem_processes > 0 {
                items.push((t("popup.file_cache"), format_bytes(m.mem_cache), ink));
            }
            ui.read(&items);
            ui.hair();
            ui.processes(&m.top_mem, ProcMode::Mem, m.top_n, true);
        },
    );
    if m.mem_processes > 0 {
        // where the physical memory goes: process private sets, kernel pools, the rest of "used"
        // (driver-locked pages such as VM memory, shared/mapped pages, hardware reserved) and
        // what is still available (the standby file cache lives in there)
        let kernel = m.mem_kernel_paged + m.mem_kernel_nonpaged;
        let other = m.mem.used.saturating_sub(m.mem_processes).saturating_sub(kernel);
        let available = m.mem.total.saturating_sub(m.mem.used);
        ui.section(&t("popup.where_it_goes"));
        let (cell, mid, cream) = (ui.p.cell, ui.p.cell.mix(crate::canvas::WHITE, 0.35), ui.p.cream);
        ui.stack(
            &[
                (t("popup.processes_private"), m.mem_processes, cell, true),
                (t("popup.kernel_pools"), kernel, mid, true),
                (t("popup.other_memory"), other, cream, false),
                (t("popup.available_memory"), available, cell, false),
            ],
            m.mem_processes + kernel + other + available,
        );
    }
    if !m.mem_modules.is_empty() {
        // installed modules from SMBIOS: slot, size, type and speed, then maker and part number
        ui.section(&t("popup.memory_modules"));
        ui.halves(&m.mem_modules, |ui, md| {
            let slot = if md.slot.trim().is_empty() { md.bank.trim().to_string() } else { md.slot.trim().to_string() };
            let mut desc = vec![format_bytes(md.size)];
            if !md.mem_type.is_empty() {
                desc.push(md.mem_type.to_string());
            }
            let speed = if md.configured_speed > 0 { md.configured_speed } else { md.speed };
            if speed > 0 {
                desc.push(format!("{speed} MT/s"));
            }
            let maker: Vec<&str> = [md.manufacturer.trim(), md.part.trim()].into_iter().filter(|s| !smbios_placeholder(s)).collect();
            let ink = ui.p.ink;
            ui.meter_row(&slot, &maker.join(" "), None, &desc.join(" \u{00B7} "), ink);
        });
    }
}

fn draw_gpu(ui: &mut Ui, m: &MetricsData) {
    let meta = if m.gpu_adapters.len() > 1 { format!("{} \u{00B7} {}", m.gpu_name, m.gpu_adapters.len()) } else { m.gpu_name.clone() };
    ui.header(&t("popup.gpu"), &meta);
    let history = m.history.len() >= 2 && m.gpu.is_some();
    let day = ui.day && history;
    let series: Vec<f32> = if day { day_values(ui, m, |x| x.gpu) } else { m.gpu_history.iter().cloned().collect() };
    let ink = ui.p.ink;
    ui.split(
        |ui| {
            let big = m.gpu.map(pct).unwrap_or_else(|| "-".into());
            let sub = if day { t("popup.last_24h") } else if m.vram_total > 0 { format_bytes(m.vram_total) } else { String::new() };
            ui.screen(&t("popup.load"), &big, &[sub], Chart::One(&series));
            if ui.keys(history, &[]) {
                day_peak(ui, m, &t("popup.peak"), |x| x.gpu, pct);
            }
        },
        |ui| {
            // what the display driver reports; nothing invented when it does not, and no item then
            let mut items = Vec::new();
            if let Some(tc) = m.gpu_temp {
                items.push((t("popup.temperature"), format!("{tc:.0} \u{00B0}C"), temp_color(ui.t, tc)));
            }
            if let Some(rpm) = m.gpu_fan_rpm {
                items.push((t("popup.fan"), format!("{rpm} RPM"), ink));
            }
            if let Some(a) = &m.gpu_primary {
                let vendor = a.vendor();
                let ids = format!("{:04X}:{:04X}", a.vendor_id, a.device_id);
                items.push((t("popup.vendor_device"), if vendor.is_empty() { ids } else { format!("{vendor} {ids}") }, ink));
                if !a.driver.is_empty() {
                    items.push((t("popup.driver"), a.driver.clone(), ink));
                }
            }
            if m.vram_total > 0 {
                items.push((t("popup.dedicated"), format_bytes(m.vram_total), ink));
            }
            if !items.is_empty() {
                ui.read(&items);
                ui.hair();
            }
            if m.gpu.is_some() {
                // the programs using it: load of their busiest engine type, and video memory
                ui.processes(&m.top_gpu, ProcMode::Gpu, m.top_n, true);
            }
        },
    );
    if m.vram_budget > 0 {
        let frac = m.vram_used as f32 / m.vram_budget as f32;
        ui.section(&t("popup.video_memory"));
        let used = if m.vram_shared { t("popup.used_shared") } else { t("popup.used") };
        let sub = format!("{} / {}", format_bytes(m.vram_used), format_bytes(m.vram_budget));
        ui.meter_row(&used, &sub, Some(frac), &pct(frac), ink);
    }
    if m.gpu_adapters.len() > 1 {
        ui.section(&t("popup.all_adapters"));
        ui.halves(&m.gpu_adapters, |ui, a| {
            let v = if a.dedicated > 0 { format_bytes(a.dedicated) } else { t("popup.shared") };
            ui.row(&a.name, &v);
        });
    }
}

fn draw_net(ui: &mut Ui, m: &MetricsData) {
    // link speed of the interface after its name and address
    let speed = m.net_ifaces.iter().find(|i| i.alias == m.net_iface).map(|i| i.speed).filter(|s| *s > 0).map(link_speed).unwrap_or_default();
    let mut meta = m.net_iface.clone();
    for part in [&m.net_ip, &speed] {
        if !part.is_empty() {
            meta.push_str(&format!(" \u{00B7} {part}"));
        }
    }
    ui.header(&t("popup.network"), &meta);
    // the legend entries switch their series in the chart on and off
    let (show_rx, show_tx) = (ui.t.net_rx, ui.t.net_tx);
    let history = m.history.len() >= 2;
    let day = ui.day && history;
    let (rx, tx): (Vec<f32>, Vec<f32>) = if day {
        (day_values(ui, m, |x| Some(x.rx)), day_values(ui, m, |x| Some(x.tx)))
    } else {
        (m.net_history.iter().map(|v| v.0).collect(), m.net_history.iter().map(|v| v.1).collect())
    };
    let (rx, tx) = (if show_rx { rx } else { Vec::new() }, if show_tx { tx } else { Vec::new() });
    let (rx, tx, max) = scale_pair(&rx, &tx, 10.0 * 1024.0);
    let (down, up) = (t("popup.download"), t("popup.upload"));
    let (cell, cream, ink) = (ui.p.cell, ui.p.cream, ui.p.ink);
    ui.split(
        |ui| {
            let (num, unit) = split_unit(&format_bytes_rate(m.net_rx));
            let second = if day { t("popup.last_24h") } else { format!("{up} {}", format_bytes_rate(m.net_tx)) };
            let scale = tf("popup.scale", &[("rate", &format_bytes_rate(max as f64))]);
            ui.screen(&down, &num, &[unit, second], Chart::Pair(&rx, &tx, scale));
            let legend = [(down.clone(), cell, show_rx, Some(Action::ToggleNetSeries(true))), (up.clone(), cream, show_tx, Some(Action::ToggleNetSeries(false)))];
            if ui.keys(history, &legend) {
                for (key, f) in [("popup.peak_down", (|x: &crate::history::Minute| Some(x.rx)) as fn(&crate::history::Minute) -> Option<f32>), ("popup.peak_up", |x| Some(x.tx))] {
                    day_peak(ui, m, &t(key), f, |v| format_bytes_rate(v as f64));
                }
            }
        },
        |ui| {
            // the internet connection as Windows sees it, and the outages of today and the last week
            use crate::metrics::online::{day_start, State};
            let now = crate::update::now_secs();
            let (state, color, on) = match m.net_state {
                State::Online => (t("online.online"), ink, true),
                State::NoInternet => (t("online.no_internet"), Color::rgb(0xFF, 0x95, 0x00), false),
                State::NoNetwork => (t("online.no_network"), Color::rgb(0xFF, 0x3B, 0x30), false),
                State::Unknown => (t("popup.na"), ui.p.dim, false),
            };
            let summary = |since: u64| {
                let list: Vec<_> = m.outages.iter().filter(|o| o.end == 0 || o.end >= since).collect();
                if list.is_empty() {
                    return t("online.none");
                }
                let secs: u64 = list.iter().map(|o| o.secs(now).min(now.saturating_sub(since))).sum();
                tf("online.count", &[("n", &list.len().to_string()), ("time", &outage_time(secs))])
            };
            // state row with its LED
            let r = ui.s(3.0) as f32;
            let (_, lh) = ui.c.measure_text("X", ui.font(11.0, FW_NORMAL));
            let p = ui.p;
            analog::led(ui.c, (ui.x + ui.w) as f32 - r - 1.0, ui.y as f32 + lh as f32 / 2.0, r, on, &p);
            ui.w -= ui.s(14.0);
            ui.row_colored(&t("online.state"), &state, color);
            ui.w += ui.s(14.0);
            ui.row(&t("online.today"), &summary(day_start(now)));
            ui.row(&t("online.week"), &summary(now.saturating_sub(7 * 86_400)));
            if let Some(last) = m.outages.last() {
                let end = if last.end == 0 { t("online.ongoing") } else { crate::aiwatch::when(last.end).rsplit(' ').next().unwrap_or_default().to_string() };
                ui.row(&t("online.last"), &format!("{}\u{2013}{end} ({})", crate::aiwatch::when(last.start), outage_time(last.secs(now))));
            }
            if !m.net_ping_host.is_empty() {
                // ICMP probe to the configured host while the popup is open
                let ms = |v: Option<f32>| v.map(|v| format!("{} ms", crate::util::format_decimal(v as f64, 1))).unwrap_or_else(|| t("popup.na"));
                ui.row(&tf("popup.ping", &[("host", &m.net_ping_host)]), &ms(m.net_latency));
                ui.row(&t("popup.jitter"), &ms(m.net_jitter));
            }
            ui.hair();
            ui.caption(&t("popup.since_start"), "");
            ui.read(&[(t("popup.received"), format_bytes(m.net_total_rx), ink), (t("popup.sent"), format_bytes(m.net_total_tx), ink)]);
        },
    );
    if !m.net_ifaces.is_empty() {
        ui.section(&t("popup.interfaces"));
        ui.halves(&m.net_ifaces, |ui, i| {
            let start = ui.y;
            // hardware name (the Windows alias when an agent sends none)
            let name = if i.description.is_empty() { i.alias.clone() } else { i.description.clone() };
            let value = if i.up { format!("{} / {}", format_bytes_rate(i.rx_bps), format_bytes_rate(i.tx_bps)) } else { t("popup.disconnected") };
            let r = ui.s(3.0) as f32;
            let (_, lh) = ui.c.measure_text("X", ui.font(11.0, FW_NORMAL));
            let p = ui.p;
            analog::led(ui.c, ui.x as f32 + r + 1.0, ui.y as f32 + lh as f32 / 2.0, r, i.up && i.enabled, &p);
            ui.indent = ui.s(14.0);
            let (lc, vc) = (ui.on_off(ui.p.ink, i.enabled), ui.on_off(if i.up { ui.p.ink } else { ui.p.dim }, i.enabled));
            ui.row_lv(&name, &value, lc, vc);
            let dc = ui.on_off(ui.p.dim, i.enabled);
            if i.up {
                // one line each: the Wi-Fi network, IPv4 addresses (every one copies on click),
                // MAC (copies), link speed
                if !i.ssid.is_empty() {
                    ui.info_row(&[(i.ssid.clone(), None)], "", dc);
                }
                if !i.ip.is_empty() {
                    // shown as "10.10.24.30/24", copied without the prefix length
                    let ips: Vec<(String, Option<String>)> = i.ip.split(", ").map(|a| (a.to_string(), Some(a.split('/').next().unwrap_or(a).to_string()))).collect();
                    ui.info_row(&ips, ", ", dc);
                }
                if !i.mac.is_empty() {
                    ui.info_row(&[(i.mac.clone(), Some(i.mac.clone()))], "", dc);
                }
                if i.speed > 0 {
                    // Wi-Fi: "150 Mbit/s (802.11n, 2.4 GHz)"
                    let speed = if i.wifi.is_empty() { link_speed(i.speed) } else { format!("{} ({})", link_speed(i.speed), i.wifi) };
                    ui.info_row(&[(speed, None)], "", dc);
                }
            }
            ui.indent = 0;
            ui.clickable(start, Action::ToggleNet(i.alias.clone()));
            ui.space(6.0);
        });
    }
}

/// "45 s", "3 min", "1 h 20 min"
fn outage_time(secs: u64) -> String {
    if secs < 60 {
        tf("ai.seconds", &[("n", &secs.to_string())])
    } else if secs < 3600 {
        tf("units.minutes", &[("m", &(secs / 60).to_string())])
    } else {
        tf("units.hours_minutes", &[("h", &(secs / 3600).to_string()), ("m", &(secs % 3600 / 60).to_string())])
    }
}

fn draw_disk(ui: &mut Ui, m: &MetricsData) {
    let line = match m.disks.len() {
        0 => String::new(),
        1 => m.disks[0].model.clone(),
        n => tf("popup.physical_disks_n", &[("n", &n.to_string())]),
    };
    ui.header(&t("popup.disk"), &line);
    let history = m.history.len() >= 2;
    let day = ui.day && history;
    let (r, w): (Vec<f32>, Vec<f32>) = if day {
        (day_values(ui, m, |x| Some(x.read)), day_values(ui, m, |x| Some(x.write)))
    } else {
        (m.disk_history.iter().map(|v| v.0).collect(), m.disk_history.iter().map(|v| v.1).collect())
    };
    let (r, w, max) = scale_pair(&r, &w, 1024.0 * 1024.0);
    let (read, write) = (t("popup.read"), t("popup.write"));
    let (cell, cream) = (ui.p.cell, ui.p.cream);
    ui.split(
        |ui| {
            let (num, unit) = split_unit(&format_bytes_rate(m.disk_read));
            let second = if day { t("popup.last_24h") } else { format!("{write} {}", format_bytes_rate(m.disk_write)) };
            let scale = tf("popup.scale", &[("rate", &format_bytes_rate(max as f64))]);
            ui.screen(&read, &num, &[unit, second], Chart::Pair(&r, &w, scale));
            let legend = [(read.clone(), cell, true, None), (write.clone(), cream, true, None)];
            if ui.keys(history, &legend) {
                for (key, f) in [("popup.peak_read", (|x: &crate::history::Minute| Some(x.read)) as fn(&crate::history::Minute) -> Option<f32>), ("popup.peak_write", |x| Some(x.write))] {
                    day_peak(ui, m, &t(key), f, |v| format_bytes_rate(v as f64));
                }
            }
        },
        |ui| {
            ui.caption(&t("popup.drives"), "");
            for d in &m.drives {
                let used = d.total.saturating_sub(d.free);
                let frac = used as f32 / d.total.max(1) as f32;
                let label = if d.label.is_empty() { d.name.clone() } else { format!("{} {}", d.name, d.label) };
                // "USB · exFAT", "NTFS", "DVD · UDF"
                let tags: Vec<&str> = [d.kind, d.fs.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
                if d.readonly {
                    // nothing can be freed on read-only media: only the capacity
                    let ink = ui.p.ink;
                    ui.meter_row(&label, &tags.join(" \u{00B7} "), None, &tf("popup.total", &[("size", &format_bytes(d.total))]), ink);
                    continue;
                }
                let col = if frac > 0.9 { RED } else if frac > 0.8 { YELLOW } else { ui.p.ink };
                ui.meter_row(&label, &tags.join(" \u{00B7} "), Some(frac), &format_bytes(d.free), col);
            }
            ui.hair();
            ui.processes(&m.top_io, ProcMode::Io, m.top_n, true);
        },
    );
    if !m.disks.is_empty() {
        ui.section(&t("popup.physical_disks"));
        ui.halves(&m.disks, |ui, d| {
            let mut parts: Vec<String> = Vec::new();
            if !d.bus.is_empty() {
                parts.push(d.bus.to_string());
            }
            match d.ssd {
                Some(true) if d.bus != "NVMe" => parts.push("SSD".into()),
                Some(false) => parts.push("HDD".into()),
                _ => {}
            }
            if d.size > 0 {
                parts.push(format_bytes(d.size));
            }
            if let Some(tc) = d.temp_c {
                parts.push(format!("{tc:.0} \u{00B0}C"));
            }
            let start = ui.y;
            let rw = format!("{} / {}", format_bytes_rate(d.read_bps), format_bytes_rate(d.write_bps));
            let col = ui.on_off(ui.p.ink, d.enabled);
            ui.meter_row(&d.model, &parts.join(" \u{00B7} "), None, &rw, col);
            ui.clickable(start, Action::ToggleDisk(d.model.clone()));
        });
    }
}

const ACCESSORY_PAGE_SIZE: usize = 4;
fn accessory_page_count(count: usize) -> usize { count.div_ceil(ACCESSORY_PAGE_SIZE).max(1) }

fn draw_battery(ui: &mut Ui, m: &MetricsData, page: usize) {
    let ink = ui.p.ink;
    if let Some(b) = m.battery {
        let state = if b.charging {
            t("popup.charging")
        } else if b.on_ac {
            t("popup.plugged_in")
        } else {
            t("popup.discharging")
        };
        ui.header(&t("popup.battery"), &state);
        ui.split(
            |ui| {
                let sub = b.remaining_secs.map(format_duration).unwrap_or_default();
                ui.screen(&t("popup.level"), &pct(b.level), &[sub], Chart::Level(b.level));
                ui.keys(false, &[]);
            },
            |ui| {
                let mut items = Vec::new();
                if let Some(s) = b.remaining_secs {
                    items.push((t("popup.time_remaining"), format_duration(s), ink));
                }
                if let Some(d) = m.battery_detail {
                    if d.rate_mw != 0 {
                        items.push((t("popup.power"), format!("{} W", crate::util::format_decimal(d.rate_mw.abs() as f64 / 1000.0, 1)), ink));
                    }
                    if d.max_mwh > 0 {
                        items.push((t("popup.capacity"), format!("{} / {} Wh", crate::util::format_decimal(d.remaining_mwh as f64 / 1000.0, 1), crate::util::format_decimal(d.max_mwh as f64 / 1000.0, 1)), ink));
                    }
                }
                if items.is_empty() {
                    items.push((t("popup.level"), pct(b.level), ink));
                }
                ui.read(&items);
                ui.hair();
                draw_accessories(ui, m, page, false);
            },
        );
    } else {
        ui.header(&t("popup.battery"), &t("popup.no_battery"));
        draw_accessories(ui, m, page, true);
    }
}

/// Paired Bluetooth accessories with their battery level, a page at a time. `wide` lays them
/// out in two columns (the panel has no system battery beside them).
fn draw_accessories(ui: &mut Ui, m: &MetricsData, page: usize, wide: bool) {
    let pages = accessory_page_count(m.accessory_batteries.len());
    let note = if pages > 1 { tf("accessories.page", &[("current", &(page + 1).to_string()), ("total", &pages.to_string())]) } else { String::new() };
    ui.caption(&t("accessories.title"), &note);
    if m.accessory_batteries.is_empty() {
        let dim = ui.p.dim;
        ui.row_lv(&t("accessories.empty"), "", dim, dim);
    } else {
        let shown: Vec<_> = m.accessory_batteries.iter().skip(page * ACCESSORY_PAGE_SIZE).take(ACCESSORY_PAGE_SIZE).filter(|d| d.level <= 100).collect();
        let row = |ui: &mut Ui, device: &&crate::metrics::accessories::AccessoryBattery| {
            let level = device.level as f32 / 100.0;
            let col = if device.level <= 15 { RED } else { ui.p.ink };
            ui.meter_row(&device.name, "", Some(level), &pct(level), col);
        };
        if wide {
            ui.halves(&shown, row);
        } else {
            for d in &shown {
                row(ui, d);
            }
        }
    }
    if pages > 1 {
        ui.space(4.0);
        let mut x = ui.x;
        if page > 0 {
            x += ui.key(&t("accessories.previous"), x, false, Some(Action::AccessoryPage(false))) + ui.s(7.0);
        }
        if page + 1 < pages {
            ui.key(&t("accessories.next"), x, false, Some(Action::AccessoryPage(true)));
        }
        ui.space(26.0 + 10.0);
    }
    if ui.t.accessory_pins.is_empty() {
        let dim = ui.p.dim;
        for line in wrap_words(ui, &t("accessories.configure")) {
            ui.info_row(&[(line, None)], "", dim);
        }
    }
}

/// Unit and number format of a LibreHardwareMonitor sensor type; None for types this panel
/// does not show (loads and data amounts are in the other panels already).
fn sensor_value(kind: &str, v: f32) -> Option<String> {
    Some(match kind {
        "Temperature" => format!("{v:.0} \u{00B0}C"),
        "Fan" => format!("{v:.0} RPM"),
        "Voltage" => format!("{} V", crate::util::format_decimal(v as f64, 3)),
        "Power" => format!("{} W", crate::util::format_decimal(v as f64, 1)),
        "Clock" => format!("{v:.0} MHz"),
        "Current" => format!("{} A", crate::util::format_decimal(v as f64, 2)),
        "Control" => crate::i18n::percent(&format!("{v:.0}")),
        _ => return None,
    })
}

fn draw_sensors(ui: &mut Ui, m: &MetricsData) {
    let status = if !m.helper_enabled {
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
    ui.header(&t("popup.sensors"), &status);
    // the helper's readings, grouped by hardware
    let mut groups: Vec<&str> = Vec::new();
    for r in &m.ext_sensors {
        if sensor_value(&r.kind, r.value).is_some() && !groups.contains(&r.hw.as_str()) {
            groups.push(&r.hw);
        }
    }
    let (ink, dim) = (ui.p.ink, ui.p.dim);
    // what Windows reports without any helper: (label, value, value colour)
    let mut builtin: Vec<(String, String, Color)> = Vec::new();
    let temp = |name: String, v: Option<f32>, th: &Theme| match v {
        Some(tc) => (name, format!("{tc:.0} \u{00B0}C"), temp_color(th, tc)),
        None => (name, t("popup.not_available"), dim),
    };
    builtin.push(temp(t("alerts.cpu_temp"), m.cpu_temp, ui.t));
    builtin.push(temp(t("alerts.gpu_temp"), m.gpu_temp, ui.t));
    if let Some(rpm) = m.gpu_fan_rpm {
        builtin.push((t("popup.fan"), format!("{rpm} RPM"), ink));
    }
    for d in &m.disks {
        builtin.push(temp(d.model.clone(), d.temp_c, ui.t));
    }
    let row = |ui: &mut Ui, (label, value, col): &(String, String, Color)| ui.row_lv(label, value, ui.p.dim, *col);
    if groups.is_empty() {
        // no helper readings: Windows' own list across the whole width
        ui.caption(&t("popup.builtin_sensors"), "");
        ui.halves(&builtin, row);
    } else {
        // Windows' list on the left, the helper's groups on the right
        ui.split(
            |ui| {
                ui.caption(&t("popup.builtin_sensors"), "");
                for b in &builtin {
                    row(ui, b);
                }
            },
            |ui| {
                for g in &groups {
                    ui.caption(g, "");
                    for r in m.ext_sensors.iter().filter(|r| r.hw == *g) {
                        if let Some(v) = sensor_value(&r.kind, r.value) {
                            let col = if r.kind == "Temperature" { temp_color(ui.t, r.value) } else { ink };
                            ui.row_colored(&r.name, &v, col);
                        }
                    }
                }
            },
        );
    }
    if m.helper_enabled && m.helper.running && !(m.helper.elevated && m.helper.pawnio) {
        ui.section(&t("popup.why_missing"));
        for line in wrap_words(ui, &t("popup.pawnio_note")) {
            ui.row_lv(&line, "", dim, dim);
        }
    }
}

/// Split a long note into lines that fit the popup width.
fn wrap_words(ui: &mut Ui, text: &str) -> Vec<String> {
    let f = ui.font(11.0, FW_NORMAL);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if line.is_empty() || ui.c.measure_text(&cand, f).0 <= ui.w {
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

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn rate_splits_into_number_and_unit() {
        assert_eq!(split_unit("24 KB/s"), ("24".to_string(), "KB/s".to_string()));
        assert_eq!(split_unit("1,2 MB/sn"), ("1,2".to_string(), "MB/sn".to_string()));
        assert_eq!(split_unit("0"), ("0".to_string(), String::new()));
    }

    #[test]
    fn pair_shares_the_larger_maximum_and_keeps_the_floor() {
        let (a, b, max) = scale_pair(&[10.0, 40.0], &[80.0], 20.0);
        assert_eq!(max, 80.0);
        assert_eq!(a, vec![0.125, 0.5]);
        assert_eq!(b, vec![1.0]);
        let (a, _, max) = scale_pair(&[1.0], &[], 20.0);
        assert_eq!(max, 20.0);
        assert_eq!(a, vec![0.05]);
    }
}

#[cfg(test)]
mod accessory_pagination_tests {
    use super::*;
    #[test]
    fn pages_cover_every_device_and_empty_list() {
        for n in [0, 1, 4, 5, 8, 9, 100] {
            let pages = accessory_page_count(n);
            assert!(pages >= 1);
            let visible = (0..pages).flat_map(|p| (0..n).skip(p * ACCESSORY_PAGE_SIZE).take(ACCESSORY_PAGE_SIZE)).collect::<Vec<_>>();
            assert_eq!(visible, (0..n).collect::<Vec<_>>());
        }
    }
}
