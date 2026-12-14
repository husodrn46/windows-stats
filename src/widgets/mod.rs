//! Taskbar widgets: BarChart, LineChart, Mini, Speed, DualChart, Battery.
//! Every widget draws into a horizontal strip of height `Theme::inner_h`.

pub mod mascot;

use crate::canvas::{ramp, Canvas, Color, FontSpec, FW_NORMAL, FW_SEMIBOLD, usage_color, GREEN, ORANGE, RED, YELLOW};
use crate::metrics::MetricsData;
use crate::util::{format_bytes_rate, format_size};

/// How a module is coloured: accent, by utilisation, monochrome, or a fixed colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ColorMode {
    /// charts in the accent colour, text values in the plain text colour
    Accent,
    /// green -> yellow -> orange -> red by value
    Utilization,
    /// everything in the text colour
    Mono,
    Fixed(Color),
}

impl ColorMode {
    pub fn parse(s: &str) -> ColorMode {
        match s {
            "accent" | "" => ColorMode::Accent,
            "utilization" => ColorMode::Utilization,
            "mono" => ColorMode::Mono,
            other => named_color(other).map(ColorMode::Fixed).unwrap_or(ColorMode::Accent),
        }
    }
}

#[derive(Clone)]
pub struct Theme {
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub light: bool,
    pub scale: f32,
    pub inner_h: i32,
    pub labels: bool,
    /// multiplier for widget text (Font size menu)
    pub font_scale: f32,
    /// draw a gap + divider between P and E cores
    pub split_pe: bool,
    /// width of chart widgets in DIP
    pub chart_w: f32,
    /// width of one core bar in DIP (Bar width in the menu)
    pub bar_w: f32,
    /// colour mode per module, indexed like MODULES
    pub modes: [ColorMode; MODULES.len()],
    pub mascot: mascot::Sprite,
    /// series shown in the network popup chart
    pub net_rx: bool,
    pub net_tx: bool,
    pub accessory_pins: Vec<String>,
    /// The LCD glass the widgets sit on (the Analog look): its palette. `text` and `dim` are
    /// its colours then and the text is mono. None draws on the bare taskbar (tests).
    pub glass: Option<crate::analog::Palette>,
}

impl Theme {
    /// DIP -> physical pixels
    pub fn s(&self, dip: f32) -> i32 {
        (dip * self.scale).round().max(1.0) as i32
    }
    /// Widget text font, scaled by the Font size setting.
    fn font(&self, dip: f32, weight: i32) -> FontSpec {
        FontSpec { px: self.s(dip * self.font_scale), weight, mono: self.glass.is_some() }
    }
    /// The caption of a widget in the UI language: a short word such as "CPU", "DİSK", "AĞ".
    pub fn label(&self, k: Kind) -> String {
        let key = format!("strip.{}", short_label(k).to_ascii_lowercase());
        let s = crate::i18n::t(&key);
        // no locale loaded (tests): the English short form
        if s == key { short_label(k).to_string() } else { s }
    }

    pub fn mode(&self, k: Kind) -> ColorMode {
        self.modes[MODULES.iter().position(|m| *m == k).unwrap_or(0)]
    }

    /// Utilisation colour flowing from `base` to yellow, orange and red (see `usage_color`),
    /// darker shades on a light taskbar so yellow/orange stay readable.
    /// The second series of a pair (upload, write): a neutral grey that reads next to the accent
    /// without competing with it.
    pub fn second(&self) -> Color {
        if let Some(p) = self.glass {
            return p.cream;
        }
        if self.light {
            Color::rgb(0x6B, 0x72, 0x80)
        } else {
            Color::rgb(0x8E, 0x95, 0x9E)
        }
    }

    pub fn usage(&self, v: f32, base: Color) -> Color {
        if self.light {
            ramp(v, &[(0.5, base), (0.6, Color::rgb(0xB8, 0x86, 0x00)), (0.75, Color::rgb(0xE0, 0x5A, 0x00)), (0.9, Color::rgb(0xD3, 0x2F, 0x2F))])
        } else {
            usage_color(v, base)
        }
    }

    /// Colour for chart geometry (bars, lines) of a module at value `v` (0..1).
    pub fn chart_color(&self, k: Kind, v: f32) -> Color {
        match self.mode(k) {
            ColorMode::Accent => self.accent,
            ColorMode::Utilization => self.usage(v, self.accent),
            ColorMode::Mono => self.text,
            ColorMode::Fixed(c) => c,
        }
    }

    /// Width of chart lines: a little over one pixel, crisp at every scale.
    pub fn line_w(&self) -> f32 {
        (1.25 * self.scale).max(1.0)
    }

    /// The frame of a chart or of the core bars: a faint rounded panel instead of a hard outline.
    /// The ground of a chart in the strip: a faint rounded fill, no outline (a frame around every
    /// small chart made the taskbar look busy).
    pub fn chart_frame(&self, c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
        if self.glass.is_some() {
            return; // the glass is the ground; dot charts draw their unlit cells
        }
        let r = self.s(3.0) as f32;
        c.fill_round_rect(x, y, w, h, r, self.text.alpha(if self.light { 0.06 } else { 0.07 }));
    }

    /// Colour for a text value of a module.
    pub fn value_color(&self, k: Kind, v: f32) -> Color {
        match self.mode(k) {
            ColorMode::Accent | ColorMode::Mono => self.text,
            ColorMode::Utilization => self.usage(v, self.text),
            ColorMode::Fixed(c) => c,
        }
    }
}

// ---------------------------------------------------------------- palette

pub const BLUE: Color = Color::rgb(0x2E, 0x7C, 0xF6);

/// (config name, i18n key of the menu title, colour). "system" is resolved from the Windows accent colour.
pub const PALETTE: &[(&str, &str, Color)] = &[
    ("system", "colour.system", BLUE),
    ("orange", "colour.orange", crate::analog::ORANGE),
    ("blue", "colour.blue", BLUE),
    ("green", "colour.green", Color::rgb(0x34, 0xC7, 0x59)),
    ("red", "colour.red", Color::rgb(0xFF, 0x3B, 0x30)),
    ("yellow", "colour.yellow", Color::rgb(0xFF, 0xCC, 0x00)),
    ("purple", "colour.purple", Color::rgb(0xAF, 0x52, 0xDE)),
    ("pink", "colour.pink", Color::rgb(0xFF, 0x2D, 0x55)),
    ("teal", "colour.teal", Color::rgb(0x30, 0xB0, 0xC7)),
    ("cyan", "colour.cyan", Color::rgb(0x32, 0xAD, 0xE6)),
    ("indigo", "colour.indigo", Color::rgb(0x58, 0x56, 0xD6)),
    ("white", "colour.white", Color::rgb(0xFF, 0xFF, 0xFF)),
    ("black", "colour.black", Color::rgb(0x00, 0x00, 0x00)),
];

/// Palette name or "#RRGGBB" -> colour.
pub fn named_color(name: &str) -> Option<Color> {
    if name == "system" {
        return Some(crate::util::system_accent_color().unwrap_or(BLUE));
    }
    if let Some((_, _, c)) = PALETTE.iter().find(|(n, _, _)| *n == name) {
        return Some(*c);
    }
    Color::from_hex(name)
}

/// Module a widget belongs to (one popup per kind).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Cpu,
    Gpu,
    Mem,
    Disk,
    Net,
    Battery,
    Sensors,
    Mascot,
}

impl Kind {
    /// Translated module name for the menu.
    pub fn title(self) -> String {
        crate::i18n::t(match self {
            Kind::Cpu => "module.cpu",
            Kind::Gpu => "module.gpu",
            Kind::Mem => "module.ram",
            Kind::Disk => "module.disk",
            Kind::Net => "module.network",
            Kind::Battery => "module.battery",
            Kind::Sensors => "module.sensors",
            Kind::Mascot => "module.mascot",
        })
    }
}

/// Every available widget, in module order. (kind, config name, i18n key of the menu title)
pub const CATALOG: &[(Kind, &str, &str)] = &[
    (Kind::Cpu, "cpu_bars", "widget.bar_chart"),
    (Kind::Cpu, "cpu_line", "widget.line_chart"),
    (Kind::Cpu, "cpu_mini", "widget.mini"),
    (Kind::Cpu, "cpu_ring", "widget.ring"),
    (Kind::Gpu, "gpu", "widget.mini"),
    (Kind::Gpu, "gpu_line", "widget.line_chart"),
    (Kind::Gpu, "gpu_ring", "widget.ring"),
    (Kind::Mem, "mem", "widget.mini"),
    (Kind::Mem, "mem_line", "widget.line_chart"),
    (Kind::Mem, "mem_ring", "widget.ring"),
    (Kind::Mem, "mem_text", "widget.used_free"),
    (Kind::Disk, "disk", "widget.speed"),
    (Kind::Disk, "disk_chart", "widget.chart"),
    (Kind::Net, "net", "widget.speed"),
    (Kind::Net, "net_chart", "widget.chart"),
    (Kind::Battery, "battery", "widget.battery"),
    (Kind::Sensors, "temp", "widget.temperature"),
    (Kind::Mascot, "mascot", "widget.mascot"),
];

pub const MODULES: &[Kind] = &[Kind::Cpu, Kind::Gpu, Kind::Mem, Kind::Disk, Kind::Net, Kind::Battery, Kind::Sensors, Kind::Mascot];

/// True for the history-chart widgets (the ones that can be stretched on a vertical taskbar).
pub fn is_chart(name: &str) -> bool {
    let n = split_name(name).1;
    n.ends_with("_line") || n.ends_with("_chart")
}

/// "machine/cpu_line" -> ("machine", "cpu_line") (winstats remote names); "cpu_line" -> ("", "cpu_line").
pub fn split_name(name: &str) -> (&str, &str) {
    match name.find('/') {
        Some(p) => (&name[..p], &name[p + 1..]),
        None => ("", name),
    }
}

fn catalog_index(name: &str) -> Option<usize> {
    let (_, base) = split_name(name);
    CATALOG.iter().position(|(_, n, _)| *n == base)
}

/// (source, module) a config name belongs to; None for unknown widgets.
fn block_key(name: &str) -> Option<(String, Kind)> {
    let (src, _) = split_name(name);
    catalog_index(name).map(|i| (src.to_string(), CATALOG[i].0))
}

/// Enable or disable a widget in the config list, keeping widgets of one module together.
pub fn toggle_widget(list: &mut Vec<String>, name: &str) {
    if let Some(i) = list.iter().position(|n| n == name) {
        list.remove(i);
        return;
    }
    let Some(idx) = catalog_index(name) else { return };
    let Some(key) = block_key(name) else { return };
    if let Some(pos) = list.iter().rposition(|n| block_key(n).as_ref() == Some(&key)) {
        list.insert(pos + 1, name.to_string());
        return;
    }
    // first widget of its module: in the module order of the catalog
    let pos = list.iter().position(|n| catalog_index(n).map(|j| j > idx).unwrap_or(false)).unwrap_or(list.len());
    list.insert(pos, name.to_string());
}

/// True for a name the builder understands.
pub fn is_known(name: &str) -> bool {
    split_name(name).0.is_empty() && catalog_index(name).is_some()
}

/// Drop unknown names (and "machine/widget" names of the remote machines winstats had) and
/// duplicates, so config indices line up with the built widget list.
pub fn normalize(list: &mut Vec<String>) {
    let mut seen: Vec<String> = Vec::new();
    list.retain(|n| {
        let ok = is_known(n) && !seen.contains(n);
        if ok {
            seen.push(n.clone());
        } else {
            crate::log!("unknown or repeated widget '{n}' in config, dropped");
        }
        ok
    });
}

/// Move every local widget of `kind` one block to the left (-1) or right (+1).
pub fn move_module(list: &mut Vec<String>, kind: Kind, dir: i32) {
    move_block(list, &(String::new(), kind), dir)
}

fn move_block(list: &mut Vec<String>, which: &(String, Kind), dir: i32) {
    move_by(list, which, dir, block_key)
}

fn move_by(list: &mut Vec<String>, which: &(String, Kind), dir: i32, key: impl Fn(&str) -> Option<(String, Kind)>) {
    // blocks of consecutive entries, in list order
    let mut blocks: Vec<((String, Kind), Vec<String>)> = Vec::new();
    for n in list.iter() {
        let Some(k) = key(n) else { continue };
        match blocks.last_mut() {
            Some((bk, names)) if *bk == k => names.push(n.clone()),
            _ => blocks.push((k, vec![n.clone()])),
        }
    }
    // merge scattered blocks of the same key into the first one so the move is predictable
    let mut merged: Vec<((String, Kind), Vec<String>)> = Vec::new();
    for (k, names) in blocks {
        if let Some((_, existing)) = merged.iter_mut().find(|(bk, _)| *bk == k) {
            existing.extend(names);
        } else {
            merged.push((k, names));
        }
    }
    let Some(pos) = merged.iter().position(|(k, _)| k == which) else { return };
    let target = pos as i32 + dir;
    if target < 0 || target >= merged.len() as i32 {
        return;
    }
    merged.swap(pos, target as usize);
    *list = merged.into_iter().flat_map(|(_, names)| names).collect();
}

pub trait Widget {
    fn kind(&self) -> Kind;
    fn width(&self, c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32;
    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData);
}

pub fn build(names: &[String]) -> Vec<Box<dyn Widget>> {
    let mut out: Vec<Box<dyn Widget>> = Vec::new();
    for n in names {
        match n.as_str() {
            "cpu_bars" => out.push(Box::new(CpuBars)),
            "cpu_line" => out.push(Box::new(Line(Kind::Cpu))),
            "cpu_mini" => out.push(Box::new(Mini(Kind::Cpu))),
            "cpu_ring" => out.push(Box::new(Ring(Kind::Cpu))),
            "gpu_ring" => out.push(Box::new(Ring(Kind::Gpu))),
            "mem_ring" => out.push(Box::new(Ring(Kind::Mem))),
            "gpu" => out.push(Box::new(Mini(Kind::Gpu))),
            "gpu_line" => out.push(Box::new(Line(Kind::Gpu))),
            "mem" => out.push(Box::new(Mini(Kind::Mem))),
            "mem_line" => out.push(Box::new(Line(Kind::Mem))),
            "mem_text" => out.push(Box::new(MemText)),
            "disk" => out.push(Box::new(Speed(Kind::Disk))),
            "disk_chart" => out.push(Box::new(DualChart(Kind::Disk))),
            "net" => out.push(Box::new(Speed(Kind::Net))),
            "net_chart" => out.push(Box::new(DualChart(Kind::Net))),
            "battery" => out.push(Box::new(BatteryWidget)),
            "temp" => out.push(Box::new(TempWidget)),
            "mascot" => out.push(Box::new(mascot::Mascot)),
            other => crate::log!("unknown widget '{other}' in config"),
        }
    }
    out
}

// ---------------------------------------------------------------- label column

/// Width of the caption column at the left of a widget, the same for every widget so the strip
/// lines up: room for a short word ("CPU", "DİSK") in the caption font, or for the widest
/// caption of the UI language when one is wider ("DISCO", "디스크").
const CAPTION_DIP: f32 = 19.0;

pub fn label_width(t: &Theme) -> i32 {
    if !t.labels {
        0
    } else if t.glass.is_some() {
        // the caption is turned upright on the glass: one line of text wide
        caption_line(t) + t.s(4.0)
    } else {
        t.s(CAPTION_DIP * t.font_scale).max(widest_caption(t)) + t.s(3.0)
    }
}

/// Font of the turned captions on the glass.
fn glass_caption_font(t: &Theme) -> FontSpec {
    t.font(7.0, FW_SEMIBOLD)
}

thread_local! {
    /// (caption font size, its line height), measured once per size
    static CAPTION_LINE: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
}

/// Height of one line of the turned caption font.
fn caption_line(t: &Theme) -> i32 {
    let f = glass_caption_font(t);
    let (px, h) = CAPTION_LINE.with(|c| c.get());
    if px == f.px {
        return h;
    }
    let h = Canvas::new().measure_text("X", f).1;
    CAPTION_LINE.with(|c| c.set((f.px, h)));
    h
}

thread_local! {
    /// (language, caption font size) -> the widest caption, measured once
    static WIDEST_CAPTION: std::cell::RefCell<Option<(String, i32, i32)>> = const { std::cell::RefCell::new(None) };
}

fn widest_caption(t: &Theme) -> i32 {
    let f = t.font(7.5, FW_NORMAL);
    let lang = crate::i18n::current();
    let cached = WIDEST_CAPTION.with(|c| c.borrow().as_ref().filter(|(l, px, _)| *l == lang && *px == f.px).map(|e| e.2));
    if let Some(w) = cached {
        return w;
    }
    let mut c = Canvas::new();
    let w = MODULES.iter().map(|k| c.measure_text(&t.label(*k), f).0).max().unwrap_or(0);
    WIDEST_CAPTION.with(|c| *c.borrow_mut() = Some((lang, f.px, w)));
    w
}

/// The caption, horizontal, small and dim, vertically centred in the caption column (the same
/// look as the caption above a percentage).
fn draw_label(c: &mut Canvas, x: i32, y: i32, t: &Theme, label: &str) {
    if !t.labels {
        return;
    }
    if t.glass.is_some() {
        // upright, read from the bottom up, centred on the row
        let f = glass_caption_font(t);
        let text = crate::i18n::upper(label);
        let (tw, _) = c.measure_text(&text, f);
        c.draw_text_up(&text, x, y + (t.inner_h - tw) / 2, f, t.dim);
        return;
    }
    let f = t.font(7.5, FW_NORMAL);
    let (_, h) = c.measure_text(label, f);
    c.draw_text(label, x, y + (t.inner_h - h) / 2, f, t.dim);
}

fn short_label(k: Kind) -> &'static str {
    match k {
        Kind::Cpu => "CPU",
        Kind::Gpu => "GPU",
        Kind::Mem => "RAM",
        Kind::Disk => "DSK",
        Kind::Net => "NET",
        Kind::Battery => "BAT",
        Kind::Sensors => "TMP",
        Kind::Mascot => "Tuş",
    }
}

/// 0..1 value of a module, if it has one.
fn value(k: Kind, m: &MetricsData) -> Option<f32> {
    match k {
        Kind::Cpu => Some(m.cpu_total),
        Kind::Gpu => m.gpu,
        Kind::Mem => Some(m.mem.pct),
        _ => None,
    }
}

fn history(k: Kind, m: &MetricsData) -> Vec<f32> {
    match k {
        Kind::Cpu => m.cpu_history.iter().cloned().collect(),
        Kind::Gpu => m.gpu_history.iter().cloned().collect(),
        Kind::Mem => m.mem_history.iter().cloned().collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- CPU bar chart

pub struct CpuBars;

/// (config name, bar width in DIP, i18n key) for the Bar width menu; "small" is the default.
pub const BAR_WIDTHS: &[(&str, f32, &str)] = &[("small", 3.0, "menu.small"), ("medium", 4.0, "menu.medium"), ("large", 5.0, "menu.large")];

pub fn bar_width_dip(name: &str) -> f32 {
    BAR_WIDTHS.iter().find(|(n, _, _)| *n == name).map(|b| b.1).unwrap_or(3.0)
}

fn bar_geometry(t: &Theme, n: usize) -> (i32, i32, i32) {
    // (bar width, gap, padding) in px: one width for every machine so bars line up across the
    // strip; only very wide parts (more than 32 cores) get thinner bars
    let bw_dip = if n > 32 { 1.0 } else { t.bar_w };
    (t.s(bw_dip), t.s(1.0), t.s(2.0))
}


impl Widget for CpuBars {
    fn kind(&self) -> Kind {
        Kind::Cpu
    }
    fn width(&self, _c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32 {
        let n = m.cpu_cores.len().max(1);
        let (bw, gap, pad) = bar_geometry(t, n);
        // each P|E boundary adds: extra space, 1px divider, extra space, plus a normal gap after it
        let extra = t.s(2.0);
        let breaks = if t.split_pe { m.cpu_breaks().iter().filter(|b| **b).count() as i32 } else { 0 };
        label_width(t) + pad * 2 + n as i32 * bw + (n as i32 - 1) * gap + breaks * (2 * extra + 1 + gap) + 2
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        draw_label(c, x, y, t, &t.label(Kind::Cpu));
        let x = x + label_width(t);
        let n = m.cpu_cores.len().max(1);
        let (bw, gap, pad) = bar_geometry(t, n);
        let box_w = self.width(c, t, m) - label_width(t);
        t.chart_frame(c, x, y, box_w, t.inner_h);
        let bottom = y + t.inner_h - 1 - pad;
        let max_h = (t.inner_h - 2 - pad * 2) as f32;
        let top_class = m.cpu_classes.iter().cloned().max().unwrap_or(0);
        let breaks_at = m.cpu_breaks();
        let mut bx = x + 1 + pad;
        for (i, v) in m.cpu_cores.iter().enumerate() {
            let class = m.cpu_classes.get(i).cloned().unwrap_or(top_class);
            if t.split_pe && breaks_at.get(i).cloned().unwrap_or(false) {
                // P|E boundary: gap, extra, divider, extra, gap (symmetric around the line)
                let extra = t.s(2.0);
                c.fill_rect(bx + extra, y + 1 + pad, 1, max_h as i32, t.dim.alpha(0.35));
                bx += extra + 1 + extra + gap;
            }
            let mut col = t.chart_color(Kind::Cpu, *v);
            if class != top_class {
                col = col.alpha(0.6); // E-cores lighter
            }
            if let Some(p) = t.glass {
                // an LED column: square cells one bar gap apart, lit from the bottom
                let pitch = bw + gap;
                let rows = (max_h as i32 + gap) / pitch;
                let lit = ((v * rows as f32).round() as i32).clamp(1, rows);
                for r in 0..rows {
                    let cy = bottom + 1 - (r + 1) * pitch + gap;
                    c.fill_rect(bx, cy, bw, bw.min(pitch - gap), if r < lit { col } else { p.cell_off() });
                }
            } else {
                // faint track so idle cores stay visible
                c.fill_rect(bx, y + 1 + pad, bw, max_h as i32, t.dim.alpha(0.12));
                c.fill_bar(bx, bottom, bw, (v * max_h).max(1.0), col);
            }
            bx += bw + gap;
        }
    }
}

// ---------------------------------------------------------------- line chart (CPU / GPU / RAM)

pub struct Line(pub Kind);

impl Widget for Line {
    fn kind(&self) -> Kind {
        self.0
    }
    fn width(&self, _c: &mut Canvas, t: &Theme, _m: &MetricsData) -> i32 {
        label_width(t) + t.s(t.chart_w)
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        draw_label(c, x, y, t, &t.label(self.0));
        let x = x + label_width(t);
        let w = t.s(t.chart_w);
        t.chart_frame(c, x, y, w, t.inner_h);
        let vals = history(self.0, m);
        let col = t.chart_color(self.0, vals.last().cloned().unwrap_or(0.0));
        let pad = t.s(1.0);
        c.area_chart(x + pad, y + pad, w - pad * 2, t.inner_h - pad * 2, &vals, col, col.alpha(0.45), t.line_w(), false);
    }
}

// ---------------------------------------------------------------- Mini (label above value)

// ---------------------------------------------------------------- ring gauge

/// A ring that fills clockwise with the module's load, the percentage inside it and the
/// vertical label beside it (CPU, memory, GPU).
pub struct Ring(pub Kind);

impl Ring {
    /// A little more than the content row, so the number inside stays readable.
    fn diameter(t: &Theme) -> i32 {
        ((t.inner_h as f32) * 1.15).round() as i32
    }
}

impl Widget for Ring {
    fn kind(&self) -> Kind {
        self.0
    }
    fn width(&self, _c: &mut Canvas, t: &Theme, _m: &MetricsData) -> i32 {
        label_width(t) + Ring::diameter(t)
    }
    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        draw_label(c, x, y, t, &t.label(self.0));
        let d = Ring::diameter(t) as f32;
        let stroke = (d * 0.11).max(2.0);
        let r = (d - stroke) / 2.0;
        let cx = (x + label_width(t)) as f32 + d / 2.0;
        let cy = y as f32 + t.inner_h as f32 / 2.0;
        let tau = std::f32::consts::PI * 2.0;
        c.stroke_arc(cx, cy, r, stroke, 0.0, tau, t.text.alpha(if t.light { 0.14 } else { 0.16 }));
        let v = value(self.0, m).map(|v| v.clamp(0.0, 1.0));
        if let Some(v) = v.filter(|v| *v > 0.005) {
            c.stroke_arc(cx, cy, r, stroke, 0.0, tau * v, t.chart_color(self.0, v));
        }
        let text = match v {
            Some(v) => format!("{}", (v * 100.0).round() as i32),
            None => "--".into(),
        };
        // sized to the ring, not to the Font size setting, so "100" always fits inside
        let f = FontSpec { px: (d * 0.37).round() as i32, weight: FW_SEMIBOLD, mono: t.glass.is_some() };
        let (tw, th) = c.measure_text(&text, f);
        let col = match v {
            Some(v) => t.value_color(self.0, v),
            None => t.dim,
        };
        c.draw_text(&text, (cx - tw as f32 / 2.0).round() as i32, (cy - th as f32 / 2.0).round() as i32, f, col);
    }
}

pub struct Mini(pub Kind);

fn pct_text(v: Option<f32>) -> String {
    match v {
        Some(v) => crate::util::format_pct(v),
        None => "--".into(),
    }
}

/// Dot pitch of the large LCD number of a Mini on the glass: seven rows filling the row.
fn mini_pitch(t: &Theme) -> i32 {
    ((t.inner_h - t.s(2.0)) / 7).max(2)
}

/// Width of a Mini's number on the glass: two digits and the percent sign.
fn mini_room(t: &Theme) -> i32 {
    crate::analog::dot_width(&crate::util::format_pct(0.99), mini_pitch(t))
}

/// The pitch at which `text` fits the room of a Mini (smaller for "100%").
fn mini_fit(t: &Theme, text: &str) -> i32 {
    let mut pitch = mini_pitch(t);
    while pitch > 1 && crate::analog::dot_width(text, pitch) > mini_room(t) {
        pitch -= 1;
    }
    pitch
}

/// The LCD palette of a module's number: the glass, lit in the value colour of the module's
/// colour mode (accent, load colour or a fixed colour).
fn value_palette(p: &crate::analog::Palette, t: &Theme, k: Kind, v: Option<f32>) -> crate::analog::Palette {
    let col = match (t.mode(k), v) {
        (ColorMode::Utilization, Some(v)) => t.usage(v, t.accent),
        (ColorMode::Fixed(c), _) => c,
        _ => return *p,
    };
    crate::analog::Palette::new(p.light, col)
}

impl Widget for Mini {
    fn kind(&self) -> Kind {
        self.0
    }
    fn width(&self, c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32 {
        if t.glass.is_some() {
            // room for two digits ("99%" as the language writes it), so the strip does not
            // jump; "100%" is drawn a little smaller in the same room
            return label_width(t) + mini_room(t);
        }
        let label = t.label(self.0);
        let v = value(self.0, m);
        let lw = c.measure_text(&label, t.font(7.5, FW_NORMAL)).0;
        let vw = c.measure_text(&pct_text(v), t.font(11.0, FW_SEMIBOLD)).0;
        // "100%", "%100", "100 %": as the language writes it
        let reserve = c.measure_text(&crate::util::format_pct(1.0), t.font(11.0, FW_SEMIBOLD)).0;
        lw.max(vw).max(reserve)
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        let label = t.label(self.0);
        let v = value(self.0, m);
        let w = self.width(c, t, m);
        if let Some(p) = t.glass {
            // the caption upright on the left, the number large in dot glyphs beside it
            draw_label(c, x, y, t, &label);
            let text = pct_text(v);
            let pitch = mini_fit(t, &text);
            let p = value_palette(&p, t, self.0, v);
            crate::analog::dot_text(c, &text, x + label_width(t), y + (t.inner_h - 7 * pitch) / 2, pitch, &p);
            return;
        }
        let lf = t.font(7.5, FW_NORMAL);
        let vf = t.font(11.0, FW_SEMIBOLD);
        let (lw, lh) = c.measure_text(&label, lf);
        let text = pct_text(v);
        let (vw, vh) = c.measure_text(&text, vf);
        let total = lh + vh - t.s(2.0);
        let top = y + (t.inner_h - total) / 2;
        c.draw_text(&label, x + (w - lw) / 2, top, lf, t.dim);
        let col = match v {
            Some(v) => t.value_color(self.0, v),
            None => t.dim,
        };
        c.draw_text(&text, x + (w - vw) / 2, top + lh - t.s(2.0), vf, col);
    }
}

// ---------------------------------------------------------------- Speed (two rows with dots)

pub struct Speed(pub Kind);

/// Colours of the two series (download/upload, read/write) under the module colour mode: the
/// first in the accent colour, the second in the theme's neutral grey.
fn pair_colors(k: Kind, t: &Theme) -> (Color, Color) {
    let default = (t.accent, t.second());
    match t.mode(k) {
        ColorMode::Accent | ColorMode::Utilization => default,
        ColorMode::Mono => (t.text, t.dim),
        ColorMode::Fixed(c) => (c, default.1),
    }
}

fn pair_now(k: Kind, m: &MetricsData, t: &Theme) -> [(f64, Color); 2] {
    let (a, b) = pair_colors(k, t);
    match k {
        Kind::Disk => [(m.disk_read, a), (m.disk_write, b)],
        _ => [(m.net_rx, a), (m.net_tx, b)],
    }
}

fn pair_history(k: Kind, m: &MetricsData, t: &Theme) -> (Vec<f32>, Vec<f32>, Color, Color, f32) {
    let (a, b) = pair_colors(k, t);
    match k {
        Kind::Disk => (
            m.disk_history.iter().map(|v| v.0).collect(),
            m.disk_history.iter().map(|v| v.1).collect(),
            a,
            b,
            1024.0 * 1024.0,
        ),
        _ => (
            m.net_history.iter().map(|v| v.0).collect(),
            m.net_history.iter().map(|v| v.1).collect(),
            a,
            b,
            10.0 * 1024.0,
        ),
    }
}

impl Widget for Speed {
    fn kind(&self) -> Kind {
        self.0
    }
    fn width(&self, c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32 {
        let f = t.font(9.0, FW_NORMAL);
        let reserve = c.measure_text(&format_bytes_rate(88.8 * 1024.0 * 1024.0), f).0;
        let cur = pair_now(self.0, m, t).iter().map(|(v, _)| c.measure_text(&format_bytes_rate(*v), f).0).max().unwrap_or(0);
        label_width(t) + t.s(4.0) + t.s(3.0) + reserve.max(cur)
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        draw_label(c, x, y, t, &t.label(self.0));
        let x = x + label_width(t);
        let f = t.font(9.0, FW_NORMAL);
        let rows = pair_now(self.0, m, t);
        let row_h = t.inner_h as f32 / 2.0;
        let dot_r = t.s(4.0) as f32 / 2.0;
        let text_x = x + t.s(4.0) + t.s(3.0);
        for (i, (v, col)) in rows.iter().enumerate() {
            let cy = y as f32 + row_h * i as f32 + row_h / 2.0;
            let active = *v > 1024.0;
            let mark = if active { *col } else { t.dim.alpha(0.35) };
            if self.0 == Kind::Net {
                // download / upload: a small drawn arrow (font arrows are hairlines at this size)
                let (ax, r) = (x as f32 + dot_r, t.s(3.5) as f32);
                let lw = (1.3 * t.scale).max(1.0);
                let (tip, tail) = if i == 0 { (cy + r, cy - r) } else { (cy - r, cy + r) };
                let wing = if i == 0 { tip - r * 0.8 } else { tip + r * 0.8 };
                c.draw_line(ax, tail, ax, tip, lw, mark);
                c.draw_line(ax - r * 0.75, wing, ax, tip, lw, mark);
                c.draw_line(ax + r * 0.75, wing, ax, tip, lw, mark);
            } else {
                c.fill_circle(x as f32 + dot_r, cy, dot_r, mark);
            }
            let s = format_bytes_rate(*v);
            let (_, th) = c.measure_text(&s, f);
            c.draw_text(&s, text_x, (cy - th as f32 / 2.0).round() as i32, f, t.text);
        }
    }
}

// ---------------------------------------------------------------- Memory text (used over free)

pub struct MemText;

impl MemText {
    fn rows(m: &MetricsData) -> [String; 2] {
        [format_size(m.mem.used), format_size(m.mem.total.saturating_sub(m.mem.used))]
    }
}

impl Widget for MemText {
    fn kind(&self) -> Kind {
        Kind::Mem
    }
    fn width(&self, c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32 {
        let f = t.font(10.0, FW_SEMIBOLD);
        let reserve = c.measure_text(&format_size(88 * 1024 * 1024 * 1024 + 900 * 1024 * 1024), f).0;
        let cur = Self::rows(m).iter().map(|v| c.measure_text(v, f).0).max().unwrap_or(0);
        label_width(t) + reserve.max(cur)
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        draw_label(c, x, y, t, &t.label(Kind::Mem));
        let x = x + label_width(t);
        let f = t.font(10.0, FW_SEMIBOLD);
        let w = self.width(c, t, m) - label_width(t);
        let row_h = t.inner_h as f32 / 2.0;
        for (i, v) in Self::rows(m).iter().enumerate() {
            let cy = y as f32 + row_h * i as f32 + row_h / 2.0;
            let (vw, vh) = c.measure_text(v, f);
            let col = if i == 0 { t.value_color(Kind::Mem, m.mem.pct) } else { t.text };
            c.draw_text(v, x + (w - vw), (cy - vh as f32 / 2.0).round() as i32, f, col);
        }
    }
}

// ---------------------------------------------------------------- dual chart (network / disk)

pub struct DualChart(pub Kind);

impl Widget for DualChart {
    fn kind(&self) -> Kind {
        self.0
    }
    fn width(&self, _c: &mut Canvas, t: &Theme, _m: &MetricsData) -> i32 {
        label_width(t) + t.s(t.chart_w)
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        draw_label(c, x, y, t, &t.label(self.0));
        let x = x + label_width(t);
        let w = t.s(t.chart_w);
        t.chart_frame(c, x, y, w, t.inner_h);
        // Stats' network chart: upload / write above the middle, download / read below,
        // each half scaled to its own peak
        let (a, b, ca, cb, floor) = pair_history(self.0, m, t);
        let pad = t.s(1.0);
        c.mirror_chart(x + pad, y + pad, w - pad * 2, t.inner_h - pad * 2, &b, &a, cb, ca, floor, t.line_w());
    }
}

// ---------------------------------------------------------------- Battery

/// Compact Unicode-safe labels; the full name remains in the Battery panel.
fn accessory_label(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control()).collect();
    let clean = clean.trim();
    if clean.is_empty() { return "BT".into(); }
    if clean.chars().count() <= 9 { clean.to_owned() } else { format!("{}…", clean.chars().take(8).collect::<String>()) }
}

/// The Battery widget has something to show, now or after a pinned accessory reconnects:
/// a system battery or at least one pin. Unpinned accessories alone do not count; they are
/// chosen in Settings > Widgets, and the first pin adds the widget.
pub fn battery_available(m: &MetricsData, pins: &[String]) -> bool {
    m.battery_available || !pins.is_empty()
}

fn accessory_columns(t: &Theme, m: &MetricsData) -> Vec<(String, String, u8)> {
    t.accessory_pins.iter().take(2).filter_map(|id| {
        m.accessory_batteries.iter().find(|d| &d.id == id && d.level <= 100)
            .map(|d| (d.id.clone(), accessory_label(&d.name), d.level))
    }).collect()
}

pub struct BatteryWidget;

impl Widget for BatteryWidget {
    fn kind(&self) -> Kind {
        Kind::Battery
    }
    fn width(&self, c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32 {
        let f = t.font(9.5, FW_NORMAL);
        // Nothing is drawn for accessories until one is pinned and connected.
        let full = c.measure_text(&crate::util::format_pct(1.0), f).0;
        let system_w = if m.battery.is_some() { full + t.s(3.0) + t.s(22.0) } else { 0 };
        system_w + accessory_columns(t, m).iter().map(|(_, label, _)| c.measure_text(label, t.font(7.5, FW_NORMAL)).0.max(full) + t.s(8.0)).sum::<i32>()
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        let f = t.font(9.5, FW_NORMAL);
        let full = c.measure_text(&crate::util::format_pct(1.0), f).0;
        let mut ax = x + if m.battery.is_some() { full + t.s(25.0) } else { 0 };
        for (_, label, level) in accessory_columns(t, m) {
            let lf = t.font(7.5, FW_NORMAL);
            let value = crate::util::format_pct(level as f32 / 100.0);
            let (lw, lh) = c.measure_text(&label, lf);
            let (vw, vh) = c.measure_text(&value, f);
            let cw = lw.max(full);
            let top = y + (t.inner_h - lh - vh) / 2;
            c.draw_text(&label, ax + (cw - lw) / 2, top, lf, t.dim);
            c.draw_text(&value, ax + (cw - vw) / 2, top + lh, f, if level <= 15 { RED } else { t.text });
            ax += cw + t.s(8.0);
        }
        let Some(b) = m.battery else { return };
        let text = crate::util::format_pct(b.level);
        let (tw, th) = c.measure_text(&text, f);
        c.draw_text(&text, x, y + (t.inner_h - th) / 2, f, t.text);
        let bx = x + tw + t.s(3.0);
        let bw = t.s(20.0);
        let bh = t.s(10.0);
        let by = y + (t.inner_h - bh) / 2;
        c.stroke_round_rect(bx, by, bw, bh, t.dim);
        c.fill_rect(bx + bw, by + bh / 2 - t.s(1.5), t.s(1.5), t.s(3.0), t.dim); // nub
        let fill_col = if b.charging || b.on_ac {
            GREEN
        } else if b.level < 0.15 {
            RED
        } else if b.level < 0.3 {
            YELLOW
        } else {
            t.text
        };
        let inner = bw - 4;
        let fw = ((inner as f32) * b.level).round().max(1.0) as i32;
        c.fill_rect(bx + 2, by + 2, fw, bh - 4, fill_col);
    }
}

// ---------------------------------------------------------------- temperature (Sensors module)

/// The CPU and GPU temperatures side by side, each with where it comes from above it, like the
/// Mini widget (a lone SSD value when neither reports); takes no room on a machine that reports
/// no temperature at all.
pub struct TempWidget;

impl TempWidget {
    /// Width of one label-over-value column; the same for every column so the strip stays
    /// steady as values change.
    fn column_w(&self, c: &mut Canvas, t: &Theme) -> i32 {
        let reserve = c.measure_text("100\u{00B0}", t.font(11.0, FW_SEMIBOLD)).0;
        let lw = c.measure_text("CPU", t.font(7.5, FW_NORMAL)).0;
        reserve.max(lw)
    }
}

fn temp_text(v: f32) -> String {
    format!("{v:.0}\u{00B0}")
}

/// Plain up to 70 °C, then yellow, orange from 80, red from 90.
/// Colour of a temperature (°C): the text colour up to 65, flowing to yellow at 70, orange at
/// 80 and red at 90 (the old steps' thresholds).
pub fn temp_color(t: &Theme, c: f32) -> Color {
    ramp(c, &[(65.0, t.text), (70.0, YELLOW), (80.0, ORANGE), (90.0, RED)])
}

impl Widget for TempWidget {
    fn kind(&self) -> Kind {
        Kind::Sensors
    }
    fn width(&self, c: &mut Canvas, t: &Theme, m: &MetricsData) -> i32 {
        let n = m.strip_temps().len() as i32;
        if n == 0 {
            return 0;
        }
        n * self.column_w(c, t) + (n - 1) * t.s(4.0)
    }
    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, m: &MetricsData) {
        let temps = m.strip_temps();
        if temps.is_empty() {
            return;
        }
        let w = self.column_w(c, t);
        let gap = t.s(4.0);
        let lf = t.font(7.5, FW_NORMAL);
        let vf = t.font(11.0, FW_SEMIBOLD);
        let mut cx = x;
        for (src, v) in temps {
            let (lw, lh) = c.measure_text(src, lf);
            let text = temp_text(v);
            let (vw, vh) = c.measure_text(&text, vf);
            let total = lh + vh - t.s(2.0);
            let top = y + (t.inner_h - total) / 2;
            c.draw_text(src, cx + (w - lw) / 2, top, lf, t.dim);
            let col = match t.mode(Kind::Sensors) {
                ColorMode::Mono => t.text,
                ColorMode::Fixed(f) => f,
                _ => temp_color(t, v),
            };
            c.draw_text(&text, cx + (w - vw) / 2, top + lh - t.s(2.0), vf, col);
            cx += w + gap;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hundred_percent_fits_the_two_digit_room() {
        let t = theme();
        let full = crate::util::format_pct(1.0);
        let pitch = mini_fit(&t, &full);
        assert!(pitch < mini_pitch(&t), "drawn smaller");
        assert!(crate::analog::dot_width(&full, pitch) <= mini_room(&t));
        assert_eq!(mini_fit(&t, &crate::util::format_pct(0.42)), mini_pitch(&t));
    }

    fn theme() -> Theme {
        Theme {
            text: Color::rgb(240, 240, 240),
            dim: Color::rgb(150, 150, 150),
            accent: BLUE,
            light: false,
            scale: 1.0,
            inner_h: 26,
            labels: true,
            font_scale: 1.0,
            split_pe: true,
            chart_w: 34.0,
            bar_w: 3.0,
            modes: [ColorMode::Accent; MODULES.len()],
            mascot: Default::default(),
            net_rx: true,
            net_tx: true,
            accessory_pins: Vec::new(),
            glass: None,
        }
    }

    #[test]
    fn accessory_labels_are_compact_and_unicode_safe() {
        assert_eq!(accessory_label("\n\t"), "BT");
        assert_eq!(accessory_label("Mouse"), "Mouse");
        assert_eq!(accessory_label("Çok uzun kulaklık"), "Çok uzun…");
    }

    #[test]
    fn battery_widget_is_offered_only_with_something_to_show() {
        let mut m = MetricsData::default();
        m.accessory_batteries = vec![crate::metrics::accessories::AccessoryBattery { id: "a".into(), name: "Mouse".into(), level: 80 }];
        // desktop, accessory connected but not pinned: nothing to show on the strip yet
        assert!(!battery_available(&m, &[]));
        assert!(accessory_columns(&theme(), &m).is_empty());
        // a pin keeps the widget useful even while the device is away
        assert!(battery_available(&MetricsData::default(), &["a".into()]));
        m.battery_available = true;
        assert!(battery_available(&m, &[]));
    }

    #[test]
    fn accessory_columns_preserve_pin_order_and_hide_missing_devices() {
        let mut t = theme();
        t.accessory_pins = vec!["b".into(), "missing".into(), "a".into()];
        let mut m = MetricsData::default();
        m.accessory_batteries = vec![
            crate::metrics::accessories::AccessoryBattery { id: "a".into(), name: "Mouse".into(), level: 100 },
            crate::metrics::accessories::AccessoryBattery { id: "b".into(), name: "Headset".into(), level: 0 },
        ];
        assert_eq!(accessory_columns(&t, &m), vec![("b".into(), "Headset".into(), 0)]);
        t.accessory_pins = vec!["b".into(), "a".into()];
        assert_eq!(accessory_columns(&t, &m).iter().map(|d| d.2).collect::<Vec<_>>(), vec![0, 100]);
        m.accessory_batteries.clear();
        assert!(accessory_columns(&t, &m).is_empty());
    }

    #[test]
    fn temperatures_flow_from_text_to_red() {
        let t = theme();
        assert_eq!(temp_color(&t, 40.0), t.text);
        assert_eq!(temp_color(&t, 65.0), t.text);
        assert_eq!(temp_color(&t, 70.0), YELLOW);
        assert_eq!(temp_color(&t, 80.0), ORANGE);
        assert_eq!(temp_color(&t, 90.0), RED);
        assert_eq!(temp_color(&t, 75.0), YELLOW.mix(ORANGE, 0.5));
    }

    #[test]
    fn ring_widgets_exist_for_cpu_memory_and_gpu() {
        for name in ["cpu_ring", "mem_ring", "gpu_ring"] {
            assert!(CATALOG.iter().any(|(_, n, label)| *n == name && *label == "widget.ring"), "{name}");
            assert_eq!(build(&[name.to_string()]).len(), 1, "{name}");
        }
        let t = theme();
        let mut c = Canvas::new();
        let w = Ring(Kind::Mem).width(&mut c, &t, &MetricsData::default());
        assert_eq!(w, label_width(&t) + 30, "a 26 px row gets a 30 px ring");
    }
}
