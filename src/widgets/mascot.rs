//! Tuş uses the original samples for state and a separate clock for walking.
use super::{Canvas, Kind, MetricsData, Theme, Widget};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Run,
    Sleep,
    Hot,
    Offline,
}

fn state(offline: bool, temp: Option<f32>, threshold: Option<f32>, idle: Duration) -> State {
    if offline {
        State::Offline
    } else if temp.is_some_and(|v| v >= threshold.unwrap_or(85.0)) {
        State::Hot
    } else if idle >= Duration::from_secs(20) {
        State::Sleep
    } else {
        State::Run
    }
}

impl State {
    fn frames(self) -> (usize, usize) {
        match self {
            Self::Run => (0, 6),
            Self::Sleep => (6, 2),
            Self::Hot => (8, 4),
            Self::Offline => (12, 4),
        }
    }

    fn interval(self, cpu: f32) -> u32 {
        match self {
            Self::Run => (333.0 - (cpu.clamp(0.1, 0.9) - 0.1) * 260.0).round() as u32,
            Self::Sleep => 1500,
            Self::Hot => 250,
            Self::Offline => 500,
        }
    }
}

pub fn animate(placed: bool, hidden: bool, enabled: bool) -> bool {
    placed && !hidden && enabled
}

#[derive(Default)]
pub struct Animation {
    idle_since: Option<Instant>,
    state: State,
    phase: usize,
    pub timer: Option<u32>,
    sprite: Sprite,
    x: i32,
    y: i32,
    background: Vec<u32>,
}

impl Animation {
    pub fn sample(&mut self, now: Instant, cpu: f32) {
        if cpu < 0.08 {
            self.idle_since.get_or_insert(now);
        } else {
            self.idle_since = None;
        }
    }

    pub fn update(&mut self, m: &MetricsData, threshold: Option<f32>, enabled: bool, sprite: &mut Sprite) -> Option<u32> {
        let idle = self.idle_since.map_or(Duration::ZERO, |start| start.elapsed());
        let next = state(m.outage_secs.is_some(), m.cpu_temp, threshold, idle);
        if next != self.state || !enabled {
            self.phase = 0;
        }
        self.state = next;
        sprite.frame = next.frames().0 + self.phase;
        enabled.then(|| next.interval(m.cpu_total))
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

    pub fn redraw(&mut self, canvas: &mut Canvas) {
        self.advance();
        let s = self.sprite;
        let rows = canvas.region_mut(self.x, self.y, s.w, s.h);
        for (row, saved) in rows.zip(self.background.chunks_exact(s.w as usize)) {
            row.copy_from_slice(saved);
        }
        s.paint(canvas, self.x, self.y);
    }

    fn advance(&mut self) {
        let (first, count) = self.state.frames();
        self.phase = (self.phase + 1) % count;
        self.sprite.frame = first + self.phase;
    }
}

const PNG: [&[u8]; 4] = [
    include_bytes!("../../assets/mascot/tus-100.png"),
    include_bytes!("../../assets/mascot/tus-125.png"),
    include_bytes!("../../assets/mascot/tus-150.png"),
    include_bytes!("../../assets/mascot/tus-200.png"),
];

fn sheet_index(scale: f32) -> usize {
    [1.0, 1.25, 1.5].partition_point(|&s| s < scale)
}

struct Sheet {
    w: i32,
    h: i32,
    pixels: Vec<u32>,
}

impl Sheet {
    fn load(index: usize) -> Option<Self> {
        crate::util::com_mta();
        unsafe { Self::decode(PNG[index]).ok() }
    }

    unsafe fn decode(bytes: &'static [u8]) -> windows::core::Result<Self> {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &decoder.GetFrame(0)?)?;
        let (mut width, mut height) = (0, 0);
        source.GetSize(&mut width, &mut height)?;
        let (w, h) = ((width / 4) as i32, (height / 4) as i32);
        // Store frames contiguously so bilinear sampling never crosses a cell boundary.
        let mut pixels = Vec::with_capacity((width * height) as usize);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for i in 0..16 {
            let rect = WICRect { X: i % 4 * w, Y: i / 4 * h, Width: w, Height: h };
            source.CopyPixels(&rect, w as u32 * 4, &mut buf)?;
            pixels.extend(buf.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        }
        Ok(Self { w, h, pixels })
    }
}

#[derive(Clone, Copy, Default)]
pub struct Sprite {
    sheet: usize,
    frame: usize,
    pub w: i32,
    pub h: i32,
}

impl Sprite {
    pub fn fit(scale: f32, height: i32, available: i32) -> Self {
        let h = height.min((40.0 * scale).round() as i32).max(0);
        let w = ((h * 7 + 2) / 5).min(available.max(0));
        Self { sheet: sheet_index(scale), frame: 0, w, h: (w * 5 + 3) / 7 }
    }

    pub fn paint(self, c: &mut Canvas, x: i32, y: i32) {
        static SHEETS: [OnceLock<Option<Sheet>>; 4] = [const { OnceLock::new() }; 4];
        if let Some(s) = SHEETS[self.sheet].get_or_init(|| Sheet::load(self.sheet)) {
            let start = self.frame * (s.w * s.h) as usize;
            c.draw_image(&s.pixels[start..], s.w, s.h, x, y, self.w, self.h);
        }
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
    fn priority_and_temperature() {
        let idle = Duration::from_secs(20);
        assert_eq!(state(true, Some(95.0), None, idle), State::Offline);
        assert_eq!(state(false, Some(85.0), None, idle), State::Hot);
        assert_eq!(state(false, Some(84.9), None, idle), State::Sleep);
        assert_eq!(state(false, Some(75.0), Some(75.0), idle), State::Hot);
        assert_eq!(state(false, Some(88.0), Some(90.0), idle), State::Sleep);
        assert_eq!(state(false, None, Some(10.0), idle), State::Sleep);
        assert_eq!(state(false, None, None, Duration::from_millis(19999)), State::Run);
    }

    #[test]
    fn continuous_idle_and_static_frames() {
        let mut a = Animation::default();
        let mut sprite = Sprite::default();
        let now = Instant::now();
        let m = MetricsData::default();
        a.sample(now - Duration::from_secs(20), 0.079);
        a.sample(now, 0.01);
        assert_eq!(a.update(&m, None, true, &mut sprite), Some(1500));
        a.sprite = sprite;
        a.advance();
        assert_eq!(a.sprite.frame, 7);
        assert_eq!(a.update(&m, None, false, &mut sprite), None);
        assert_eq!(sprite.frame, 6);
        a.sample(now, 0.08);
        a.sample(now, 0.01);
        a.update(&m, None, true, &mut sprite);
        assert_eq!(sprite.frame, 0);
        let offline = MetricsData { outage_secs: Some(0), ..Default::default() };
        a.update(&offline, None, false, &mut sprite);
        assert_eq!(sprite.frame, 12);
    }

    #[test]
    fn frame_times() {
        for (cpu, ms) in [(0.0, 333), (0.1, 333), (0.5, 229), (0.9, 125), (1.0, 125)] {
            assert_eq!(State::Run.interval(cpu), ms);
        }
        assert_eq!(State::Hot.interval(0.0), 250);
        assert_eq!(State::Offline.interval(1.0), 500);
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
            a.redraw(&mut canvas);
            assert_ne!(pixels(&mut canvas), first);
            for _ in 1..6 {
                a.redraw(&mut canvas);
            }
            assert_eq!(pixels(&mut canvas), first);
            if let Some(dir) = std::env::var_os("WINDOWS_STATS_DEBUG_DUMP") {
                canvas.save_bmp(&std::path::Path::new(&dir).join(format!("tus-{dpi}.bmp"))).unwrap();
            }
        }
    }

    #[test]
    fn wic_decodes_all_frames_as_premultiplied_bgra() {
        for (i, size) in [(56, 40), (70, 50), (84, 60), (112, 80)].into_iter().enumerate() {
            let s = Sheet::load(i).unwrap();
            assert_eq!((s.w, s.h), size);
            let area = (s.w * s.h) as usize;
            assert_eq!(s.pixels.len(), 16 * area);
            for frame in s.pixels.chunks_exact(area) {
                assert!(frame.contains(&0));
                assert!(frame.iter().any(|p| p >> 24 == 255));
                assert!(frame.iter().all(|p| {
                    let [b, g, r, a] = p.to_le_bytes();
                    b.max(g).max(r) <= a
                }));
            }
        }
    }
}
