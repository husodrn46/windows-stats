//! The "Analog" look shared by the panels, the strip and the settings window: a warm grey
//! device body with engraved labels, physical keys with LEDs, and dark LCD glass whose dot
//! cells glow in the accent colour, the same as on the website. Sizes are physical pixels;
//! callers scale DIP values first.

use crate::canvas::{Canvas, Color, WHITE};

/// Orange of the website; the default accent of the Analog look.
pub const ORANGE: Color = Color::rgb(0xFF, 0x60, 0x29);

/// Colours of one theme (light or dark Windows) and accent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub light: bool,
    pub body: Color,
    pub body_hi: Color,
    pub body_lo: Color,
    /// outline of the body
    pub edge: Color,
    /// engraved line: dark half, light half
    pub hair: Color,
    pub hair_hi: Color,
    pub ink: Color,
    pub dim: Color,
    pub faint: Color,
    pub key: Color,
    pub key_lo: Color,
    pub key_ink: Color,
    /// the bevelled ring around LCD glass: top, middle, bottom
    pub ring: [Color; 3],
    /// lit cells: top row, the next two rows, the rest
    pub cell_hi: Color,
    pub cell_mid: Color,
    pub cell: Color,
    /// the second series of a pair chart (upload, write) and the "other" share of a stack
    pub cream: Color,
    /// LCD text (labels on the glass)
    pub lcd_text: Color,
}

fn luminance(c: Color) -> f32 {
    (0.2126 * c.r as f32 + 0.7152 * c.g as f32 + 0.0722 * c.b as f32) / 255.0
}

impl Palette {
    pub fn new(light: bool, accent: Color) -> Self {
        // the cells must glow on dark glass: a black or nearly black accent takes the default
        let accent = if luminance(accent) < 0.18 { ORANGE } else { Color { a: 255, ..accent } };
        let cream = if accent == ORANGE { Color::rgb(0xFF, 0xE1, 0xC2) } else { accent.mix(WHITE, 0.72) };
        let cells = (accent.mix(WHITE, 0.42), accent.mix(WHITE, 0.15), accent);
        let lcd_text = accent.mix(WHITE, 0.2);
        if light {
            Self {
                light,
                body: Color::rgb(0xEB, 0xEA, 0xE6),
                body_hi: Color::rgb(0xF8, 0xF8, 0xF5),
                body_lo: Color::rgb(0xD6, 0xD5, 0xCF),
                edge: Color::rgb(0xB4, 0xB3, 0xAC),
                hair: Color::rgb(0xCF, 0xCE, 0xC8),
                hair_hi: Color::rgb(0xFB, 0xFB, 0xF9),
                ink: Color::rgb(0x1B, 0x1C, 0x1C),
                dim: Color::rgb(0x6B, 0x6C, 0x67),
                faint: Color::rgb(0x9A, 0x9B, 0x95),
                key: Color::rgb(0xF3, 0xF3, 0xF0),
                key_lo: Color::rgb(0xC9, 0xC9, 0xC4),
                key_ink: Color::rgb(0x1D, 0x1E, 0x1E),
                ring: [Color::rgb(0x7A, 0x7B, 0x76), Color::rgb(0xC4, 0xC4, 0xC0), Color::rgb(0xFD, 0xFD, 0xFB)],
                cell_hi: cells.0,
                cell_mid: cells.1,
                cell: cells.2,
                cream,
                lcd_text,
            }
        } else {
            Self {
                light,
                body: Color::rgb(0x2A, 0x2A, 0x28),
                body_hi: Color::rgb(0x35, 0x35, 0x33),
                body_lo: Color::rgb(0x21, 0x21, 0x1F),
                edge: Color::rgb(0x0D, 0x0D, 0x0C),
                hair: Color::rgb(0x1B, 0x1B, 0x1A),
                hair_hi: Color::rgb(0x3A, 0x3A, 0x37),
                ink: Color::rgb(0xEC, 0xEB, 0xE6),
                dim: Color::rgb(0xA3, 0xA3, 0x9C),
                faint: Color::rgb(0x74, 0x74, 0x6E),
                key: Color::rgb(0x3B, 0x3B, 0x39),
                key_lo: Color::rgb(0x25, 0x25, 0x24),
                key_ink: Color::rgb(0xE9, 0xE8, 0xE3),
                ring: [Color::rgb(0x0C, 0x0C, 0x0B), Color::rgb(0x1A, 0x1A, 0x19), Color::rgb(0x45, 0x45, 0x42)],
                cell_hi: cells.0,
                cell_mid: cells.1,
                cell: cells.2,
                cream,
                lcd_text,
            }
        }
    }

    /// Colour of a lit cell `from_top` rows below the top of its column.
    pub fn cell_at(&self, from_top: i32) -> Color {
        match from_top {
            0 => self.cell_hi,
            1 | 2 => self.cell_mid,
            _ => self.cell,
        }
    }

    pub fn cell_off(&self) -> Color {
        self.cell.alpha(0.075)
    }
}

/// Three-stop vertical ramp at `f` (0 top .. 1 bottom).
fn ramp3(c: [Color; 3], f: f32) -> Color {
    if f < 0.5 { c[0].mix(c[1], f * 2.0) } else { c[1].mix(c[2], (f - 0.5) * 2.0) }
}

/// The device body: light top edge, flat middle, darker bottom, a fine outline and a highlight
/// along the top. `alpha` is the body opacity (the panel opacity setting).
pub fn body(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), r: f32, p: &Palette, alpha: u8) {
    let a = alpha as f32 / 255.0;
    let (top, low) = ((h as f32 * 0.09).max(1.0), h as f32 * 0.8);
    c.fill_round_rect_fn(x, y, w, h, r, |_, dy| {
        let f = dy as f32;
        let col = if f < top {
            p.body_hi.mix(p.body, f / top)
        } else if f > low {
            p.body.mix(p.body_lo, (f - low) / (h as f32 - low).max(1.0))
        } else {
            p.body
        };
        col.alpha(a)
    });
    c.stroke_round_rect_r(x, y, w, h, r, p.edge.alpha(if p.light { 1.0 } else { 0.9 }));
    let hi = if p.light { WHITE.alpha(0.85) } else { WHITE.alpha(0.08) };
    c.fill_rect(x + r as i32, y + 1, w - 2 * r as i32, 1, hi);
}

/// Engraved line: one dark pixel row over a light one, scaled.
pub fn hair(c: &mut Canvas, x: i32, y: i32, w: i32, px: i32, p: &Palette) {
    let half = (px / 2).max(1);
    c.fill_rect(x, y, w, half, p.hair);
    c.fill_rect(x, y + half, w, half, p.hair_hi);
}

/// Bevelled ring that holds LCD glass; the glass goes `inset` inside it.
pub fn well(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: f32, p: &Palette) {
    let ring = p.ring;
    c.fill_round_rect_fn(x, y, w, h, r, |_, dy| ramp3(ring, dy as f32 / h.max(1) as f32));
}

/// Dark LCD glass: a diagonal sheen from top-left, a darker inner top, a black outline.
pub fn glass(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: f32) {
    let (a, b, d) = (Color::rgb(0x25, 0x25, 0x24), Color::rgb(0x1E, 0x1E, 0x1C), Color::rgb(0x16, 0x16, 0x16));
    let span = (w + h / 2).max(1) as f32;
    c.fill_round_rect_fn(x, y, w, h, r, |dx, dy| {
        // 114 degrees: mostly left to right, a little top to bottom
        let f = (dx as f32 + dy as f32 * 0.45) / span;
        let base = if f < 0.35 { a.mix(b, f / 0.35) } else { b.mix(d, ((f - 0.35) / 0.3).min(1.0)) };
        // inner shadow along the top edge
        if dy < 3 { base.mix(Color::rgb(0, 0, 0), 0.35 - dy as f32 * 0.1) } else { base }
    });
    c.stroke_round_rect_r(x, y, w, h, r, Color::rgb(0, 0, 0));
}

/// One dot cell. `pitch` is the cell grid; the cell leaves a gap of about a quarter pitch.
/// A lit cell carries a faint halo (the glow of the website's cells) where the gap is wide
/// enough to keep the cells apart; at 100% a halo would fill the gap and blur the glyphs.
pub fn cell(c: &mut Canvas, x: i32, y: i32, pitch: i32, col: Color, glow: bool) {
    let s = cell_size(pitch);
    if glow && pitch - s >= 2 {
        c.fill_rect(x - 1, y - 1, s + 2, s + 2, col.alpha(0.16));
    }
    c.fill_rect(x, y, s, s, col);
}

pub fn cell_size(pitch: i32) -> i32 {
    (pitch - ((pitch as f32 * 0.28).round() as i32).max(1)).max(1)
}

/// 5x7 dot glyphs of the LCD numbers (digits, signs, the few letters of units).
fn glyph(ch: char) -> &'static [&'static str] {
    glyph_opt(ch).unwrap_or(&["000", "000", "000", "000", "000", "000", "000"])
}

/// `text` can be drawn in dot glyphs: every character but spaces has one.
pub fn dot_ok(text: &str) -> bool {
    text.chars().all(|ch| ch == ' ' || glyph_opt(ch).is_some())
}

fn glyph_opt(ch: char) -> Option<&'static [&'static str]> {
    Some(match ch {
        '0' => &["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
        '1' => &["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
        '2' => &["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
        '3' => &["11111", "00010", "00100", "00010", "00001", "10001", "01110"],
        '4' => &["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
        '5' => &["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
        '6' => &["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
        '7' => &["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
        '8' => &["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
        '9' => &["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
        '%' => &["11000", "11001", "00010", "00100", "01000", "10011", "00011"],
        ',' => &["000", "000", "000", "000", "000", "010", "100"],
        '.' => &["0", "0", "0", "0", "0", "0", "1"],
        '-' | '\u{2212}' | '\u{2013}' => &["000", "000", "000", "111", "000", "000", "000"],
        '\u{00B0}' => &["010", "101", "010", "000", "000", "000", "000"],
        'C' => &["01110", "10001", "10000", "10000", "10000", "10001", "01110"],
        'G' => &["01110", "10001", "10000", "10111", "10001", "10001", "01111"],
        'B' => &["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
        'M' => &["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
        'K' | 'k' => &["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
        'W' => &["10001", "10001", "10001", "10101", "10101", "10101", "01010"],
        'V' => &["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
        _ => return None,
    })
}

/// Width in pixels of `text` in dot glyphs at `pitch` (one empty column between glyphs).
pub fn dot_width(text: &str, pitch: i32) -> i32 {
    let cols: i32 = text.chars().map(|ch| glyph(ch)[0].len() as i32 + 1).sum();
    (cols - 1).max(0) * pitch
}

/// LCD number: `text` in dot glyphs, lit rows shaded from the top like the chart cells.
pub fn dot_text(c: &mut Canvas, text: &str, x: i32, y: i32, pitch: i32, p: &Palette) -> i32 {
    let mut cx = x;
    for ch in text.chars() {
        let g = glyph(ch);
        for (r, row) in g.iter().enumerate() {
            for (i, b) in row.bytes().enumerate() {
                if b == b'1' {
                    cell(c, cx + i as i32 * pitch, y + r as i32 * pitch, pitch, p.cell_at(r as i32), true);
                }
            }
        }
        cx += (g[0].len() as i32 + 1) * pitch;
    }
    cx - x - pitch
}

/// The value of `values` (oldest first) shown in column `i` of `cols`: the newest at the right.
fn sample(values: &[f32], i: i32, cols: i32) -> f32 {
    if values.is_empty() || cols <= 0 {
        return 0.0;
    }
    if values.len() as i32 >= cols {
        values[values.len() - cols as usize + i as usize]
    } else {
        // fewer samples than columns: stretch them over the width
        values[(i as usize * values.len()) / cols as usize]
    }
}

/// Lit rows for a 0..1 value: at least one for anything above zero.
fn lit_rows(v: f32, rows: i32) -> i32 {
    if v <= 0.0 { 0 } else { ((v.min(1.0) * rows as f32).round() as i32).max(1) }
}

/// Dot-matrix chart of a 0..1 series: one column per cell, unlit cells faintly visible.
pub fn dot_chart(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), pitch: i32, values: &[f32], p: &Palette) {
    let (cols, rows) = (w / pitch, h / pitch);
    for i in 0..cols {
        let lit = lit_rows(sample(values, i, cols), rows);
        for r in 0..rows {
            let (cx, cy) = (x + i * pitch, y + (rows - 1 - r) * pitch);
            if r < lit {
                cell(c, cx, cy, pitch, p.cell_at(lit - 1 - r), true);
            } else {
                cell(c, cx, cy, pitch, p.cell_off(), false);
            }
        }
    }
}

/// Two 0..1 series on one grid: the smaller value of each column in front in the cell colour,
/// the rest of the larger above it; the second series' surplus is cream (no glow).
pub fn dot_pair(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), pitch: i32, a: &[f32], b: &[f32], p: &Palette) {
    let (cols, rows) = (w / pitch, h / pitch);
    for i in 0..cols {
        let (la, lb) = (lit_rows(sample(a, i, cols), rows), lit_rows(sample(b, i, cols), rows));
        let (lo, hi) = (la.min(lb), la.max(lb));
        for r in 0..rows {
            let (cx, cy) = (x + i * pitch, y + (rows - 1 - r) * pitch);
            if r < lo {
                cell(c, cx, cy, pitch, p.cell_at(lo - 1 - r), true);
            } else if r < hi {
                if lb > la {
                    cell(c, cx, cy, pitch, p.cream, false);
                } else {
                    cell(c, cx, cy, pitch, p.cell_at(hi - 1 - r), true);
                }
            } else {
                cell(c, cx, cy, pitch, p.cell_off(), false);
            }
        }
    }
}

/// Horizontal meter: `frac` of the cells lit, the leading one brightest.
pub fn dot_meter(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), pitch: i32, frac: f32, p: &Palette) {
    let (cols, rows) = (w / pitch, (h / pitch).max(1));
    let lit = (frac.clamp(0.0, 1.0) * cols as f32).round() as i32;
    for i in 0..cols {
        for r in 0..rows {
            let (cx, cy) = (x + i * pitch, y + r * pitch);
            if i < lit {
                cell(c, cx, cy, pitch, if i == lit - 1 { p.cell_hi } else { p.cell }, true);
            } else {
                cell(c, cx, cy, pitch, p.cell_off(), false);
            }
        }
    }
}

/// Shares of a whole as consecutive runs of cells in the given colours; the remainder unlit.
pub fn dot_stack(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), pitch: i32, parts: &[(f32, Color, bool)], p: &Palette) {
    let (cols, rows) = (w / pitch, (h / pitch).max(1));
    let mut edges = Vec::with_capacity(parts.len());
    let mut acc = 0.0;
    for (share, _, _) in parts {
        acc += share.max(0.0);
        edges.push((acc.min(1.0) * cols as f32).round() as i32);
    }
    for i in 0..cols {
        let seg = edges.iter().position(|e| i < *e);
        for r in 0..rows {
            let (cx, cy) = (x + i * pitch, y + r * pitch);
            match seg {
                Some(k) => cell(c, cx, cy, pitch, parts[k].1, parts[k].2),
                None => cell(c, cx, cy, pitch, p.cell_off(), false),
            }
        }
    }
}

/// Round LED: a lit one glows in the accent, an unlit one is a small grey dimple.
pub fn led(c: &mut Canvas, cx: f32, cy: f32, r: f32, on: bool, p: &Palette) {
    if on {
        c.fill_circle(cx, cy, r * 2.0, p.cell.alpha(0.16));
        c.fill_circle(cx, cy, r * 1.35, p.cell.alpha(0.28));
        c.fill_circle(cx, cy, r + 0.6, p.cell.mix(Color::rgb(0x84, 0x39, 0x21), 0.6));
        c.fill_circle(cx, cy, r, p.cell.mix(Color::rgb(0xF5, 0x3D, 0x00), 0.35));
        c.fill_circle(cx - r * 0.12, cy - r * 0.32, r * 0.45, p.cell_hi.mix(Color::rgb(0xFF, 0xD9, 0xA1), 0.6));
    } else if p.light {
        c.fill_circle(cx, cy + 0.6, r, WHITE.alpha(0.45));
        c.fill_circle(cx, cy, r, Color::rgb(0x8A, 0x8B, 0x85));
        c.fill_circle(cx, cy - r * 0.3, r * 0.6, Color::rgb(0x6E, 0x6F, 0x6A));
    } else {
        c.fill_circle(cx, cy, r, Color::rgb(0x4A, 0x4A, 0x47));
        c.fill_circle(cx, cy - r * 0.3, r * 0.6, Color::rgb(0x33, 0x33, 0x31));
    }
}

/// Physical key: a raised face with a lip below, or pressed (dark, sunk by `sink` px).
/// Returns the colour for its label and the y offset of the face.
pub fn key(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), r: f32, pressed: bool, hover: bool, p: &Palette) -> (Color, i32) {
    let lip = (h as f32 * 0.12).round().max(2.0) as i32;
    if pressed {
        let (a, b) = if p.light { (Color::rgb(0x37, 0x38, 0x36), Color::rgb(0x27, 0x28, 0x26)) } else { (Color::rgb(0x1D, 0x1D, 0x1C), Color::rgb(0x14, 0x14, 0x13)) };
        let fy = y + lip;
        c.fill_round_rect_fn(x, fy, w, h, r, |_, dy| a.mix(b, dy as f32 / h.max(1) as f32));
        c.stroke_round_rect_r(x, fy, w, h, r, Color::rgb(0x12, 0x13, 0x11));
        c.fill_rect(x + r as i32, fy + 1, w - 2 * r as i32, 1, WHITE.alpha(if p.light { 0.18 } else { 0.07 }));
        return (Color::rgb(0xFF, 0xFF, 0xFF), lip);
    }
    let (lip1, lip2, outline) = if p.light {
        (Color::rgb(0xA9, 0xA9, 0xA3), Color::rgb(0x6C, 0x6D, 0x68), Color::rgb(0x8E, 0x8E, 0x88))
    } else {
        (Color::rgb(0x1A, 0x1A, 0x19), Color::rgb(0x0A, 0x0A, 0x09), Color::rgb(0x0B, 0x0B, 0x0A))
    };
    // lip: two darker layers under the face, a soft shadow below
    c.fill_round_rect(x, y + lip + 1, w, h, r, Color::rgb(0, 0, 0).alpha(if p.light { 0.16 } else { 0.4 }));
    c.fill_round_rect(x, y + lip, w, h, r, lip2);
    c.fill_round_rect(x, y + lip / 2, w, h, r, lip1);
    let (k, k_lo) = (if hover { p.key.mix(WHITE, if p.light { 0.4 } else { 0.06 }) } else { p.key }, p.key_lo);
    c.fill_round_rect_fn(x, y, w, h, r, |_, dy| {
        let f = dy as f32 / h.max(1) as f32;
        if f < 0.6 { k } else { k.mix(k_lo, (f - 0.6) / 1.0) }
    });
    c.stroke_round_rect_r(x, y, w, h, r, outline);
    c.fill_rect(x + r as i32, y + 1, w - 2 * r as i32, 1, WHITE.alpha(if p.light { 0.7 } else { 0.11 }));
    (p.key_ink, 0)
}

/// A raised key in the accent colour, for the one action a page leads with.
/// Returns the colour for its label and the y offset of the face.
#[inline(never)]
pub fn accent_key(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), r: f32, hover: bool, p: &Palette) -> (Color, i32) {
    let lip = (h as f32 * 0.12).round().max(2.0) as i32;
    let black = Color::rgb(0, 0, 0);
    let face = if hover { p.cell.mix(WHITE, 0.12) } else { p.cell };
    let (rim, low) = (p.cell.mix(black, 0.38), face.mix(black, 0.12));
    c.fill_round_rect(x, y + lip + 1, w, h, r, black.alpha(if p.light { 0.18 } else { 0.4 }));
    c.fill_round_rect(x, y + lip, w, h, r, rim.mix(black, 0.3));
    c.fill_round_rect(x, y + lip / 2, w, h, r, rim);
    c.fill_round_rect_fn(x, y, w, h, r, |_, dy| {
        let f = dy as f32 / h.max(1) as f32;
        if f < 0.5 { face } else { face.mix(low, (f - 0.5) * 2.0) }
    });
    c.stroke_round_rect_r(x, y, w, h, r, rim);
    c.fill_rect(x + r as i32, y + 1, w - 2 * r as i32, 1, WHITE.alpha(0.35));
    (if luminance(p.cell) > 0.55 { Color::rgb(0x1B, 0x1C, 0x1C) } else { WHITE }, 0)
}

/// Screw head with a slot.
pub fn screw(c: &mut Canvas, cx: f32, cy: f32, r: f32, p: &Palette) {
    let (rim, face, slot) = if p.light {
        (Color::rgb(0x76, 0x77, 0x74), Color::rgb(0xC2, 0xC2, 0xBE), Color::rgb(0x5A, 0x5B, 0x57))
    } else {
        (Color::rgb(0x0D, 0x0D, 0x0C), Color::rgb(0x40, 0x40, 0x3D), Color::rgb(0x1E, 0x1E, 0x1C))
    };
    c.fill_circle(cx, cy, r + 0.7, rim);
    c.fill_circle(cx, cy, r, face);
    c.fill_circle(cx - r * 0.3, cy - r * 0.3, r * 0.45, face.mix(WHITE, if p.light { 0.4 } else { 0.1 }));
    let d = r * 0.72;
    c.draw_line(cx - d * 0.77, cy - d * 0.64, cx + d * 0.77, cy + d * 0.64, (r * 0.32).max(1.0), slot);
}

/// Speaker grille: a grid of small holes.
pub fn grille(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, step: i32, p: &Palette) {
    let hole = if p.light { Color::rgb(0x3B, 0x3C, 0x39).alpha(0.75) } else { Color::rgb(0x12, 0x12, 0x11).alpha(0.9) };
    let r = (step as f32 * 0.21).max(0.7);
    let mut yy = y + step / 2;
    while yy < y + h {
        let mut xx = x + step / 2;
        while xx < x + w {
            c.fill_circle(xx as f32, yy as f32, r, hole);
            xx += step;
        }
        yy += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_text_width_counts_glyph_columns_and_gaps() {
        // "%19": 5 + 1 + 5 + 1 + 5 columns
        assert_eq!(dot_width("%19", 4), 17 * 4);
        assert_eq!(dot_width("1,5", 2), (5 + 1 + 3 + 1 + 5) * 2);
        assert_eq!(dot_width("", 4), 0);
    }

    #[test]
    fn unknown_characters_are_blank_not_missing() {
        assert_eq!(dot_width("?", 3), 3 * 3);
    }

    #[test]
    fn only_values_with_glyphs_go_on_dots() {
        assert!(dot_ok("86 \u{00B0}C") && dot_ok("%92") && dot_ok("4,2 GB") && dot_ok("0.3.1"));
        assert!(!dot_ok("34 min") && !dot_ok("v0.3.1"));
    }

    #[test]
    fn newest_sample_is_in_the_last_column() {
        let v: Vec<f32> = (0..100).map(|i| i as f32 / 100.0).collect();
        assert_eq!(sample(&v, 9, 10), 0.99);
        assert_eq!(sample(&v, 0, 10), 0.90);
        // fewer samples than columns: stretched, first and last kept
        let few = [0.1, 0.9];
        assert_eq!(sample(&few, 0, 10), 0.1);
        assert_eq!(sample(&few, 9, 10), 0.9);
        assert_eq!(sample(&[], 3, 10), 0.0);
    }

    #[test]
    fn any_load_lights_at_least_one_row() {
        assert_eq!(lit_rows(0.0, 20), 0);
        assert_eq!(lit_rows(0.001, 20), 1);
        assert_eq!(lit_rows(0.5, 20), 10);
        assert_eq!(lit_rows(3.0, 20), 20);
    }

    #[test]
    fn black_accent_falls_back_to_orange_cells() {
        assert_eq!(Palette::new(true, Color::rgb(0, 0, 0)).cell, ORANGE);
        let blue = Color::rgb(0x2E, 0x7C, 0xF6);
        assert_eq!(Palette::new(false, blue).cell, blue);
        let p = Palette::new(false, ORANGE);
        assert_eq!(p.cell_at(0), p.cell_hi);
        assert_eq!(p.cell_at(2), p.cell_mid);
        assert_eq!(p.cell_at(5), p.cell);
    }

    #[test]
    fn cells_leave_a_gap() {
        assert_eq!(cell_size(4), 3);
        assert_eq!(cell_size(6), 4);
        assert_eq!(cell_size(1), 1);
    }
}
