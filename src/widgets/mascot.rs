//! Tuş: sample-driven state, one animation clock, two cached atlases.
use super::{Canvas, Kind, MetricsData, Theme, Widget};
use crate::canvas::Color;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

const MIN_MS: u32 = 72;
const SLEEP_AFTER: Duration = Duration::from_secs(20);

fn step_ms(cpu: f32) -> u32 {
    ((160.0 - 1.1 * (cpu * 100.0 - 10.0).clamp(0.0, 80.0)).round() as u32).max(MIN_MS)
}

// LCD atlas order in tools/mascot/tus.js.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Face {
    #[default]
    Normal, Left, Right, Half, Blink, Tired, Yawn, Deep, Shut, Z, Zz, Stretch,
    Wow, Hot, Fire, Alarm, Static, Noise, Lost, Dark, Happy, Up, Down, Wink,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    Offline, Hot, Jump, Recover, Wake, Cursor, Leave, Sleep, Idle,
    #[default]
    Walk,
}

// Body, face, milliseconds. The prefix plays once, then loop from the given
// index. None ends the clip and immediately selects from the latest inputs.
type Frame = (usize, Face, u32);
impl State {
    fn clip(self) -> (&'static [Frame], Option<usize>) {
        use Face::*;
        match self {
            Self::Offline => (&[
                (11, Alarm, 150), (19, Static, 90), (10, Noise, 90), (19, Static, 90),
                (12, Lost, 520), (12, Dark, 520),
            ], Some(4)),
            Self::Hot => (&[
                (12, Alarm, 100), (16, Wow, 110), (11, Wow, 120), (12, Hot, 120),
                (10, Hot, 250), (11, Fire, 250), (11, Hot, 250), (10, Fire, 250),
            ], Some(4)),
            Self::Jump => (&[
                (12, Half, 72), (16, Up, 72), (17, Happy, 72),
                (18, Happy, 80), (16, Happy, 72), (12, Blink, 72),
            ], None),
            Self::Recover => (&[(12, Shut, 95), (10, Half, 95), (11, Happy, 220)], None),
            Self::Wake => (&[
                (13, Shut, 140), (12, Half, 110), (10, Up, 110), (15, Stretch, 270), (11, Happy, 110),
            ], None),
            Self::Cursor => (&[(11, Normal, 680)], Some(0)),
            Self::Leave => (&[(10, Wink, 210)], None),
            Self::Sleep => (&[
                (11, Tired, 200), (11, Yawn, 220), (11, Deep, 460),
                (10, Yawn, 160), (12, Shut, 130), (13, Shut, 140),
                (14, Z, 1500), (14, Zz, 1500),
            ], Some(6)),
            Self::Idle => (&[
                (10, Normal, 680), (11, Left, 580), (11, Normal, 340),
                (10, Normal, 650), (10, Right, 670), (11, Normal, 580), (10, Normal, 500),
            ], Some(0)),
            // Body and duration depend on phase and CPU.
            Self::Walk => (&[(0, Normal, 160); 10], Some(0)),
        }
    }
}

pub fn animate(placed: bool, hidden: bool, enabled: bool) -> bool {
    placed && !hidden && enabled
}

#[derive(Default)]
pub struct Animation {
    idle_since: Option<Instant>,
    alert: Option<State>,
    cpu: f32,
    cursor: Option<Face>,
    clicked: bool,
    left: bool,
    state: State,
    phase: usize,
    last_frame: Option<Instant>,
    body_at: Option<Instant>,
    blink_at: Option<Instant>,
    blink: usize,
    pub timer: Option<u32>,
    sprite: Sprite,
    x: i32,
    y: i32,
    background: Vec<u32>,
}

impl Animation {
    pub fn sample(&mut self, now: Instant, cpu: f32) {
        self.cpu = cpu;
        if cpu < 0.08 && self.cursor.is_none() {
            self.idle_since.get_or_insert(now);
        } else {
            self.idle_since = None;
        }
    }

    pub fn pointer(&mut self, point: Option<(i32, i32)>) -> bool {
        let face = point.map(|(x, y)| {
            let dx = x - self.x - self.sprite.w / 2;
            let dy = y - self.y - self.sprite.h / 2;
            if dx.abs().max(dy.abs()) <= self.sprite.h / 10 {
                Face::Normal
            } else if dx.abs() > dy.abs() {
                if dx < 0 { Face::Left } else { Face::Right }
            } else if dy < 0 { Face::Up } else { Face::Down }
        });
        if face == self.cursor {
            return false;
        }
        self.cursor = face;
        self.left = face.is_none();
        self.idle_since = (self.left && self.cpu < 0.08).then(Instant::now);
        true
    }

    pub fn stop(&mut self) {
        self.pointer(None);
        self.left = false;
        self.clicked = false;
        self.last_frame = None;
        self.blink = 0;
        self.blink_at = None;
    }

    pub fn click(&mut self) {
        self.clicked = self.timer.is_some() && self.alert.is_none();
        self.idle_since = (self.cpu < 0.08 && self.cursor.is_none()).then(Instant::now);
    }

    fn select(&self, now: Instant, finished: bool, enabled: bool) -> State {
        use State::*;
        if let Some(alert) = self.alert {
            return alert;
        }
        if enabled {
            match self.state {
                _ if self.clicked => return Jump,
                Jump if !finished => return Jump,
                Hot | Offline => return Recover,
                Recover if !finished => return Recover,
                Sleep if self.cursor.is_some() || self.cpu >= 0.08 => return Wake,
                Wake if !finished => return Wake,
                _ if self.cursor.is_some() => return Cursor,
                _ if self.left => return Leave,
                Leave if !finished => return Leave,
                _ => {}
            }
        }
        if self.cpu >= 0.08 {
            Walk
        } else if self.idle_since.is_some_and(|t| now.duration_since(t) >= SLEEP_AFTER) {
            Sleep
        } else {
            Idle
        }
    }

    pub fn update(&mut self, m: &MetricsData, threshold: Option<f32>, enabled: bool, sprite: &mut Sprite) -> Option<u32> {
        self.cpu = m.cpu_total;
        self.alert = if m.outage_secs.is_some() {
            Some(State::Offline)
        } else if m.cpu_temp.is_some_and(|v| v >= threshold.unwrap_or(85.0)) {
            Some(State::Hot)
        } else {
            None
        };
        self.sprite.w = sprite.w;
        self.sprite.h = sprite.h;
        self.sprite.sheet = sprite.sheet;
        let interval = self.frame(Instant::now(), enabled, false);
        *sprite = self.sprite;
        interval
    }

    // Only timer ticks advance a clip. Repainting the strip (including glide
    // frames) must neither restart a transition nor postpone the next tick.
    fn frame(&mut self, now: Instant, enabled: bool, tick: bool) -> Option<u32> {
        let next = self.select(now, false, enabled);
        if !enabled {
            self.state = next;
            self.phase = next.clip().1.unwrap_or(0);
            self.last_frame = None;
            self.blink_at = None;
            self.blink = 0;
            self.clicked = false;
            self.left = false;
            self.compose();
            return None;
        }
        let changed = next != self.state || self.last_frame.is_none()
            || (next == State::Cursor && self.cursor != Some(self.sprite.face));
        if next != State::Jump || self.state == State::Jump {
            self.clicked = false;
        }
        if next != State::Leave {
            self.left = false;
        }
        if self.last_frame.is_some_and(|t| now.duration_since(t) < Duration::from_millis(MIN_MS.into())) {
            return if changed { Some(MIN_MS) } else { self.timer.or(Some(MIN_MS)) };
        }
        if changed {
            if next != self.state || self.last_frame.is_none() {
                self.phase = 0;
            }
            self.state = next;
            self.body_at = Some(now);
            self.clicked = false;
            self.left = false;
        } else if tick {
            // Align the body to the nearest blink frame, without speeding up
            // breathing or advancing a slow step on every LCD change.
            let elapsed = now.duration_since(self.body_at.unwrap()).as_millis();
            if self.blink == 0 || elapsed + 36 >= self.body_ms() as u128 {
                self.phase += 1;
                let (frames, repeat) = self.state.clip();
                if self.phase == frames.len() {
                    if repeat.is_none() {
                        self.state = self.select(now, true, true);
                    }
                    self.phase = repeat.unwrap_or(0);
                }
                self.body_at = Some(now);
            }
        } else {
            // The needle moves with the next frame too. A sample just before
            // a tick must not slip in an extra redraw within the 72 ms floor.
            return Some(self.interval());
        }
        self.last_frame = Some(now);
        if matches!(self.state, State::Walk | State::Idle) {
            if tick && self.blink_at.is_some_and(|t| now >= t) {
                self.blink = (self.blink + 1) % 4;
                if self.blink == 0 {
                    self.blink_at = None;
                }
            }
            if self.blink_at.is_none() {
                use std::hash::BuildHasher;
                let jitter = std::collections::hash_map::RandomState::new().hash_one(now) % 3001;
                self.blink_at = Some(now + Duration::from_millis(3000 + jitter));
            }
        } else {
            self.blink_at = None;
            self.blink = 0;
        }
        self.compose();
        Some(self.interval())
    }

    fn body_ms(&self) -> u32 {
        if self.state == State::Walk {
            step_ms(self.cpu)
        } else {
            self.state.clip().0[self.phase].2
        }
    }

    fn interval(&self) -> u32 {
        match self.blink {
            1 | 3 => MIN_MS,
            2 => 86,
            _ => {
                // Finish the current step after the LCD has reopened.
                let elapsed = self.last_frame.zip(self.body_at)
                    .map_or(0, |(last, body)| last.duration_since(body).as_millis() as u32);
                self.body_ms().saturating_sub(elapsed).max(MIN_MS)
            }
        }
    }

    fn compose(&mut self) {
        let (pose, face, _) = self.state.clip().0[self.phase];
        self.sprite.pose = if self.state == State::Walk { self.phase } else { pose };
        self.sprite.cpu = self.cpu;
        self.sprite.face = match self.blink {
            1 | 3 => Face::Half,
            2 => Face::Blink,
            _ if self.state == State::Cursor => self.cursor.unwrap_or_default(),
            _ => face,
        };
    }

    // Preserve the hit-test alpha and hover plate behind the transparent sprite.
    pub fn capture(&mut self, canvas: &mut Canvas, x: i32, y: i32, sprite: Sprite) {
        self.x = x;
        self.y = y;
        self.sprite = sprite;
        self.background.clear();
        for row in canvas.region_mut(x, y, sprite.w, sprite.h) {
            self.background.extend_from_slice(row);
        }
    }

    pub fn redraw(&mut self, canvas: &mut Canvas, tick: bool) -> (Option<u32>, bool) {
        let previous = self.sprite;
        let interval = self.frame(Instant::now(), true, tick);
        if self.sprite == previous {
            return (interval, false);
        }
        self.restore_and_paint(canvas);
        (interval, true)
    }

    fn restore_and_paint(&self, canvas: &mut Canvas) {
        let s = self.sprite;
        let rows = canvas.region_mut(self.x, self.y, s.w, s.h);
        for (row, saved) in rows.zip(self.background.chunks_exact(s.w as usize)) {
            row.copy_from_slice(saved);
        }
        s.paint(canvas, self.x, self.y);
    }
}

const PNG: [(&[u8], &[u8]); 4] = [
    (include_bytes!("../../assets/mascot/govde-100.png"), include_bytes!("../../assets/mascot/lcd-100.png")),
    (include_bytes!("../../assets/mascot/govde-125.png"), include_bytes!("../../assets/mascot/lcd-125.png")),
    (include_bytes!("../../assets/mascot/govde-150.png"), include_bytes!("../../assets/mascot/lcd-150.png")),
    (include_bytes!("../../assets/mascot/govde-200.png"), include_bytes!("../../assets/mascot/lcd-200.png")),
];

// (top, horizontal shift), in the same order as poses in tus.js.
const POSES: [(i32, i32); 20] = [
    (6, 1), (7, 1), (6, 0), (5, 0), (5, 1),
    (6, 1), (7, 1), (6, 0), (5, 0), (5, 1),
    (6, 0), (5, 0), (7, 0), (9, 0), (11, 0),
    (3, 0), (4, 0), (3, 0), (3, 0), (6, -1),
];

fn angle(cpu: f32, pose: usize) -> f32 {
    let wobble = if pose < 10 { [0.0, 5.0, 2.0, -3.0, -4.0][pose % 5] } else { 0.0 };
    -126.0 + 252.0 * cpu.clamp(0.0, 1.0) + wobble
}

fn sheet_index(scale: f32) -> usize {
    [1.0, 1.25, 1.5].partition_point(|&s| s < scale)
}

struct Sheet {
    w: i32,
    h: i32,
    pixels: Vec<u32>,
}

impl Sheet {
    fn cell(&self, index: usize) -> &[u32] {
        let area = (self.w * self.h) as usize;
        &self.pixels[index * area..(index + 1) * area]
    }

    fn load(index: usize) -> Option<(Self, Self)> {
        crate::util::com_mta();
        let (body, lcd) = PNG[index];
        unsafe { Some((Self::decode(body, 5, 4).ok()?, Self::decode(lcd, 6, 4).ok()?)) }
    }

    unsafe fn decode(bytes: &'static [u8], cols: i32, rows: i32) -> windows::core::Result<Self> {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &decoder.GetFrame(0)?)?;
        let (mut width, mut height) = (0, 0);
        source.GetSize(&mut width, &mut height)?;
        let (w, h) = (width as i32 / cols, height as i32 / rows);
        // Store frames contiguously so bilinear sampling never crosses a cell boundary.
        let mut pixels = Vec::with_capacity((width * height) as usize);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for i in 0..cols * rows {
            let rect = WICRect { X: i % cols * w, Y: i / cols * h, Width: w, Height: h };
            source.CopyPixels(&rect, w as u32 * 4, &mut buf)?;
            pixels.extend(buf.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        }
        Ok(Self { w, h, pixels })
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Sprite {
    sheet: usize,
    pose: usize,
    face: Face,
    cpu: f32,
    pub w: i32,
    pub h: i32,
}

impl Sprite {
    pub fn fit(scale: f32, height: i32, available: i32) -> Self {
        let h = height.min((40.0 * scale).round() as i32).max(0);
        let w = ((h * 7 + 2) / 5).min(available.max(0));
        Self { sheet: sheet_index(scale), w, h: (w * 5 + 3) / 7, ..Self::default() }
    }

    /// Tuş asleep and still, at its full size for `scale`, for pictures outside the strip.
    pub fn asleep(scale: f32) -> Self {
        Self { pose: 14, face: Face::Zz, ..Self::fit(scale, i32::MAX, i32::MAX) }
    }

    pub fn paint(self, c: &mut Canvas, x: i32, y: i32) {
        static SHEETS: [OnceLock<Option<(Sheet, Sheet)>>; 4] = [const { OnceLock::new() }; 4];
        let Some((body, lcd)) = SHEETS[self.sheet].get_or_init(|| Sheet::load(self.sheet)) else { return };
        let (top, shift) = POSES[self.pose];
        let scale = self.w as f32 / 56.0;
        let px = |v: i32| (v as f32 * scale).round() as i32;
        c.draw_image(body.cell(self.pose), body.w, body.h, x, y, self.w, self.h);
        c.draw_image(lcd.cell(self.face as usize), lcd.w, lcd.h,
            x + px(18 + shift), y + px(3 + top), px(24), px(12));

        // draw_line already computes antialiased coverage with round caps.
        let (sin, cos) = angle(self.cpu, self.pose).to_radians().sin_cos();
        let cx = x as f32 + (12 + shift) as f32 * scale;
        let cy = y as f32 + (8.5 + top as f32) * scale;
        c.draw_line(cx + sin * 0.7 * scale, cy - cos * 0.7 * scale,
            cx + sin * 3.16 * scale, cy - cos * 3.16 * scale, 1.02 * scale, Color::rgb(255, 112, 41));
    }
}

pub struct Mascot;

impl Widget for Mascot {
    fn kind(&self) -> Kind {
        Kind::Mascot
    }

    fn width(&self, _: &mut Canvas, t: &Theme, _: &MetricsData) -> i32 {
        t.mascot.w
    }

    fn draw(&self, c: &mut Canvas, x: i32, y: i32, t: &Theme, _: &MetricsData) {
        t.mascot.paint(c, x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_and_static_faces() {
        let mut a = Animation::default();
        let mut sprite = Sprite::default();
        let mut m = MetricsData { outage_secs: Some(0), cpu_temp: Some(85.0), ..Default::default() };
        a.sample(Instant::now() - SLEEP_AFTER, 0.0);
        for (offline, temp, threshold, face) in [
            (true, 95.0, None, Face::Lost),
            (false, 85.0, None, Face::Hot),
            (false, 84.9, None, Face::Z),
            (false, 75.0, Some(75.0), Face::Hot),
            (false, 88.0, Some(90.0), Face::Z),
        ] {
            m.outage_secs = offline.then_some(0);
            m.cpu_temp = Some(temp);
            assert_eq!(a.update(&m, threshold, false, &mut sprite), None);
            assert_eq!(sprite.face, face);
        }
        let now = Instant::now();
        a.clicked = true;
        a.cursor = Some(Face::Left);
        a.alert = Some(State::Hot);
        assert_eq!(a.select(now, false, true), State::Hot);
        a.alert = None;
        assert_eq!(a.select(now, false, true), State::Jump);
        a.clicked = false;
        assert_eq!(a.select(now, false, true), State::Wake);
        a.state = State::Hot;
        assert_eq!(a.select(now, false, true), State::Recover);
        a.state = State::Walk;
        assert_eq!(a.select(now, false, true), State::Cursor);
    }

    #[test]
    fn continuous_idle_and_wake() {
        let mut a = Animation::default();
        let t = Instant::now();
        a.sample(t, 0.079);
        a.sample(t + SLEEP_AFTER, 0.08);
        assert_eq!(a.select(t + SLEEP_AFTER, false, true), State::Walk);
        let t = t + SLEEP_AFTER;
        a.sample(t, 0.01);
        a.sample(t + Duration::from_secs(19), 0.0);
        let mut now = t + SLEEP_AFTER;
        assert_eq!(a.select(now - Duration::from_millis(1), false, true), State::Idle);
        for ms in [200, 220, 460, 160, 130, 140, 1500, 1500] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            now += Duration::from_millis(ms.into());
        }
        a.pointer(Some((-20, 0)));
        for ms in [140, 110, 110, 270, 110, 680] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            now += Duration::from_millis(ms.into());
        }
        assert_eq!(a.sprite.face, Face::Left);
        a.pointer(None);
        assert_eq!(a.frame(now, true, false), Some(210));
        assert_eq!(a.sprite.face, Face::Wink);
    }

    #[test]
    fn transitions_once_and_latest_sample_wins() {
        let mut now = Instant::now();
        let mut a = Animation { alert: Some(State::Offline), ..Default::default() };
        for ms in [150, 90, 90, 90, 520, 520, 520] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            let phase = a.phase;
            a.sample(now, 0.5);
            a.frame(now + Duration::from_millis(75), true, false);
            assert_eq!(a.phase, phase);
            now += Duration::from_millis(ms.into());
        }
        a.alert = Some(State::Hot);
        for ms in [100, 110, 120, 120, 250, 250, 250, 250, 250] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            now += Duration::from_millis(ms.into());
        }
        a.alert = None;
        for ms in [95, 95, 220] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            a.sample(now, 0.02);
            now += Duration::from_millis(ms.into());
        }
        assert_eq!(a.frame(now, true, true), Some(680));
        a.timer = Some(680);
        a.click();
        now += Duration::from_millis(72);
        for ms in [72, 72, 72, 80, 72, 72] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            a.sample(now, 0.9);
            now += Duration::from_millis(ms.into());
        }
        a.frame(now, true, true);
        assert_eq!(a.state, State::Walk);
    }

    #[test]
    fn cadence_and_late_ticks() {
        for (cpu, ms) in [(0.08, 160), (0.10, 160), (0.50, 116), (0.90, 72), (1.0, 72)] {
            assert_eq!(step_ms(cpu), ms);
        }
        let mut a = Animation::default();
        let t = Instant::now();
        a.sample(t, 1.0);
        a.frame(t, true, false);
        let late = t + Duration::from_secs(2);
        a.frame(late, true, true);
        a.frame(late + Duration::from_millis(71), true, true);
        assert_eq!(a.phase, 1);
        a.frame(late + Duration::from_millis(72), true, true);
        assert_eq!(a.phase, 2);
        a.sample(late + Duration::from_millis(150), 0.95);
        a.frame(late + Duration::from_millis(150), true, false);
        assert_eq!(a.sprite.cpu, 1.0);
        a.frame(late + Duration::from_millis(160), true, true);
        assert_eq!(a.sprite.cpu, 0.95);
    }

    #[test]
    fn blink_preserves_breathing_phase() {
        let mut a = Animation::default();
        let mut now = Instant::now();
        a.sample(now, 0.01);
        a.frame(now, true, false);
        now += Duration::from_millis(680);
        a.blink_at = Some(now);
        for ms in [72, 86, 72, 350] {
            assert_eq!(a.frame(now, true, true), Some(ms));
            assert_eq!(a.phase, 1);
            now += Duration::from_millis(ms.into());
        }
        assert_eq!(a.frame(now, true, true), Some(340));
        assert_eq!(a.phase, 2);
    }

    #[test]
    fn needle_angles_and_wobble() {
        for (cpu, degrees) in [(0.0, -126.0), (0.5, 0.0), (1.0, 126.0)] {
            assert_eq!(angle(cpu, 10), degrees);
        }
        assert_eq!(angle(0.5, 6), 5.0);
        assert_eq!(angle(0.5, 9), -4.0);
    }

    #[test]
    fn timer_requires_all_three_conditions() {
        assert!(animate(true, false, true));
        assert!(!animate(false, false, true));
        assert!(!animate(true, true, true));
        assert!(!animate(true, false, false));
    }

    #[test]
    fn scale_and_vertical_fit() {
        for (scale, index) in [(1.0, 0), (1.1, 1), (1.25, 1), (1.5, 2), (1.75, 3), (2.5, 3)] {
            assert_eq!(sheet_index(scale), index);
        }
        let s = Sprite::fit(1.75, 84, 100);
        assert_eq!((s.w, s.h), (98, 70));
        let s = Sprite::fit(1.25, 60, 42);
        assert_eq!((s.w, s.h), (42, 30));
    }

    #[test]
    fn redraw_restores_the_original_background_at_each_scale() {
        for dpi in [100, 125, 150, 175, 200] {
            let scale = dpi as f32 / 100.0;
            let height = 48 * dpi / 100;
            let sprite = Sprite::fit(scale, height, i32::MAX);
            let mut canvas = Canvas::new();
            canvas.resize(sprite.w + 12, height);
            let mut a = Animation::default();
            let y = (height - sprite.h) / 2;
            a.capture(&mut canvas, 6, y, sprite);
            sprite.paint(&mut canvas, 6, y);
            let pixels = |c: &mut Canvas| c.region_mut(6, y, sprite.w, sprite.h)
                .flat_map(|row| row.iter().copied()).collect::<Vec<_>>();
            let first = pixels(&mut canvas);
            a.sprite.pose = 5;
            a.sprite.face = Face::Wink;
            a.restore_and_paint(&mut canvas);
            assert_ne!(pixels(&mut canvas), first);
            a.sprite = sprite;
            a.restore_and_paint(&mut canvas);
            assert_eq!(pixels(&mut canvas), first);
            if let Some(dir) = std::env::var_os("WINDOWS_STATS_DEBUG_DUMP") {
                canvas.save_bmp(&std::path::Path::new(&dir).join(format!("tus-{dpi}.bmp"))).unwrap();
            }
        }
    }

    #[test]
    fn wic_decodes_all_frames_as_premultiplied_bgra() {
        for (i, size) in [(56, 40), (70, 50), (84, 60), (112, 80)].into_iter().enumerate() {
            let (body, lcd) = Sheet::load(i).unwrap();
            let lcd_size = (size.0 * 24 / 56, size.1 * 12 / 40);
            for (s, size, count) in [(body, size, 20), (lcd, lcd_size, 24)] {
                assert_eq!((s.w, s.h), size);
                let area = (s.w * s.h) as usize;
                assert_eq!(s.pixels.len(), count * area);
                for frame in s.pixels.chunks_exact(area) {
                    assert!(frame.contains(&0));
                    assert!(frame.iter().any(|p| p >> 24 > 0));
                    assert!(frame.iter().all(|p| {
                        let [b, g, r, a] = p.to_le_bytes();
                        b.max(g).max(r) <= a
                    }));
                }
            }
        }
    }
}
