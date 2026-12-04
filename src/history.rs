//! Minute history: once a minute, the averages of the main figures (and the highest temperatures)
//! go into a CSV file per local day next to the settings (`history\2026-12-04.csv`), kept for a
//! week. The panels show the last 24 hours from it; the files open in any spreadsheet. Local only.

use crate::metrics::MetricsData;
use std::sync::Arc;

/// Days of files kept.
const KEEP_DAYS: u64 = 7;
const HEADER: &str = "unix_time,local_time,cpu_pct,mem_pct,gpu_pct,down_bytes_s,up_bytes_s,disk_read_bytes_s,disk_write_bytes_s,cpu_temp_c,gpu_temp_c";

/// One minute.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Minute {
    /// seconds since 1970 at the start of the minute
    pub at: u64,
    /// 0..1
    pub cpu: f32,
    pub mem: f32,
    pub gpu: Option<f32>,
    /// bytes/s
    pub rx: f32,
    pub tx: f32,
    pub read: f32,
    pub write: f32,
    /// highest of the minute, °C
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
}

#[derive(Default)]
struct Sum {
    n: u32,
    cpu: f64,
    mem: f64,
    gpu: f64,
    gpu_n: u32,
    rx: f64,
    tx: f64,
    read: f64,
    write: f64,
    cpu_temp: Option<f32>,
    gpu_temp: Option<f32>,
}

pub struct Recorder {
    /// the minute being summed (its start), 0 before the first sample
    minute: u64,
    sum: Sum,
    /// the last 24 hours, oldest first; shared with the panels without copying
    pub last24: Arc<Vec<Minute>>,
    loaded: bool,
}

impl Default for Recorder {
    fn default() -> Self {
        Self { minute: 0, sum: Sum::default(), last24: Arc::new(Vec::new()), loaded: false }
    }
}

impl Recorder {
    /// Add one sample taken at `now`; when a minute is complete it is written (if `write`) and
    /// kept. Returns true when `last24` changed.
    pub fn sample(&mut self, now: u64, m: &MetricsData, write: bool) -> bool {
        let mut changed = false;
        if !self.loaded {
            self.loaded = true;
            if write {
                prune(now);
            }
            self.last24 = Arc::new(load(now));
            changed = true;
        }
        let minute = now - now % 60;
        if self.minute != 0 && minute != self.minute && self.sum.n > 0 {
            let done = self.close();
            if write {
                append(&done);
            }
            let mut v: Vec<Minute> = self.last24.iter().copied().filter(|x| x.at + 86_400 > minute).collect();
            v.push(done);
            self.last24 = Arc::new(v);
            changed = true;
        }
        if minute != self.minute {
            self.minute = minute;
            self.sum = Sum::default();
        }
        let s = &mut self.sum;
        s.n += 1;
        s.cpu += m.cpu_total as f64;
        s.mem += m.mem.pct as f64;
        if let Some(g) = m.gpu {
            s.gpu += g as f64;
            s.gpu_n += 1;
        }
        s.rx += m.net_rx;
        s.tx += m.net_tx;
        s.read += m.disk_read;
        s.write += m.disk_write;
        s.cpu_temp = max_opt(s.cpu_temp, m.cpu_temp);
        s.gpu_temp = max_opt(s.gpu_temp, m.gpu_temp);
        changed
    }

    /// The minute summed so far, as a record.
    fn close(&self) -> Minute {
        let s = &self.sum;
        let n = s.n.max(1) as f64;
        Minute {
            at: self.minute,
            cpu: (s.cpu / n) as f32,
            mem: (s.mem / n) as f32,
            gpu: (s.gpu_n > 0).then(|| (s.gpu / s.gpu_n as f64) as f32),
            rx: (s.rx / n) as f32,
            tx: (s.tx / n) as f32,
            read: (s.read / n) as f32,
            write: (s.write / n) as f32,
            cpu_temp: s.cpu_temp,
            gpu_temp: s.gpu_temp,
        }
    }

    /// The recording was switched off: forget the minute being summed.
    pub fn pause(&mut self) {
        self.minute = 0;
        self.sum = Sum::default();
    }
}

fn max_opt(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

pub fn dir() -> std::path::PathBuf {
    crate::util::config_dir().join("history")
}

/// (year, month, day) of the local day `at` falls on.
fn local_day(at: u64) -> (i64, u32, u32) {
    civil((at as i64 + crate::util::local_offset_secs()).div_euclid(86_400))
}

fn file_for(at: u64) -> std::path::PathBuf {
    let (y, m, d) = local_day(at);
    dir().join(format!("{y:04}-{m:02}-{d:02}.csv"))
}

/// Days since 1970-01-01 to (year, month, day).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

fn opt(v: Option<f32>, decimals: usize) -> String {
    v.map(|v| format!("{v:.decimals$}")).unwrap_or_default()
}

/// One CSV line (no newline).
fn line(x: &Minute) -> String {
    let local = x.at as i64 + crate::util::local_offset_secs();
    let (y, mo, d) = civil(local.div_euclid(86_400));
    let s = local.rem_euclid(86_400);
    format!(
        "{},{y:04}-{mo:02}-{d:02} {:02}:{:02},{:.1},{:.1},{},{:.0},{:.0},{:.0},{:.0},{},{}",
        x.at,
        s / 3600,
        s % 3600 / 60,
        x.cpu * 100.0,
        x.mem * 100.0,
        opt(x.gpu.map(|g| g * 100.0), 1),
        x.rx,
        x.tx,
        x.read,
        x.write,
        opt(x.cpu_temp, 0),
        opt(x.gpu_temp, 0),
    )
}

/// A CSV line back to a record (the columns `line` writes).
fn parse(l: &str) -> Option<Minute> {
    let c: Vec<&str> = l.split(',').collect();
    if c.len() < 11 {
        return None;
    }
    let f = |i: usize| c[i].trim().parse::<f32>().ok();
    Some(Minute {
        at: c[0].trim().parse().ok()?,
        cpu: f(2)? / 100.0,
        mem: f(3)? / 100.0,
        gpu: f(4).map(|g| g / 100.0),
        rx: f(5)?,
        tx: f(6)?,
        read: f(7)?,
        write: f(8)?,
        cpu_temp: f(9),
        gpu_temp: f(10),
    })
}

fn append(x: &Minute) {
    use std::io::Write;
    let path = file_for(x.at);
    let new = !path.exists();
    if new && std::fs::create_dir_all(dir()).is_err() {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        if new {
            let _ = writeln!(f, "{HEADER}");
        }
        let _ = writeln!(f, "{}", line(x));
    }
}

/// The last 24 hours from today's and yesterday's files.
fn load(now: u64) -> Vec<Minute> {
    let mut out: Vec<Minute> = Vec::new();
    for at in [now.saturating_sub(86_400), now] {
        if let Ok(text) = std::fs::read_to_string(file_for(at)) {
            out.extend(text.lines().skip(1).filter_map(parse).filter(|x| x.at + 86_400 > now && x.at <= now));
        }
    }
    out.sort_by_key(|x| x.at);
    out.dedup_by_key(|x| x.at);
    out
}

/// Remove day files older than the week kept (only files named like ours).
fn prune(now: u64) {
    let Ok(entries) = std::fs::read_dir(dir()) else { return };
    let (y, m, d) = local_day(now.saturating_sub(KEEP_DAYS * 86_400));
    let oldest = format!("{y:04}-{m:02}-{d:02}.csv");
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let ours = name.len() == 14 && name.ends_with(".csv") && name[..10].bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
        if ours && name < oldest {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// `values` (oldest first, one per minute with its time) as `buckets` points over the last 24
/// hours ending at `now`: the highest value per bucket, 0 where nothing was recorded.
pub fn buckets(list: &[Minute], now: u64, buckets: usize, value: impl Fn(&Minute) -> Option<f32>) -> Vec<f32> {
    let mut out = vec![0f32; buckets.max(1)];
    let span = 86_400f64 / out.len() as f64;
    let start = now.saturating_sub(86_400);
    for x in list.iter().filter(|x| x.at >= start && x.at <= now) {
        if let Some(v) = value(x) {
            let i = (((x.at - start) as f64 / span) as usize).min(out.len() - 1);
            out[i] = out[i].max(v);
        }
    }
    out
}

/// The highest value of the last 24 hours and when.
pub fn peak(list: &[Minute], now: u64, value: impl Fn(&Minute) -> Option<f32>) -> Option<(f32, u64)> {
    list.iter()
        .filter(|x| x.at + 86_400 > now)
        .filter_map(|x| value(x).map(|v| (v, x.at)))
        .fold(None, |best: Option<(f32, u64)>, (v, at)| match best {
            Some((b, _)) if b >= v => best,
            _ => Some((v, at)),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(cpu: f32, gpu: Option<f32>, temp: Option<f32>) -> MetricsData {
        let mut m = MetricsData { cpu_total: cpu, gpu, cpu_temp: temp, net_rx: 1000.0, ..Default::default() };
        m.mem.pct = 0.5;
        m
    }

    #[test]
    fn a_minute_is_the_average_of_its_samples() {
        let mut r = Recorder { loaded: true, ..Default::default() };
        assert!(!r.sample(600, &data(0.2, Some(0.1), Some(50.0)), false));
        assert!(!r.sample(630, &data(0.4, None, Some(70.0)), false));
        // the next minute closes the first one
        assert!(r.sample(660, &data(0.9, Some(0.5), None), false));
        let m = r.last24[0];
        assert_eq!(m.at, 600);
        assert!((m.cpu - 0.3).abs() < 1e-6);
        assert_eq!(m.gpu, Some(0.1));
        assert_eq!(m.cpu_temp, Some(70.0));
        assert!((m.rx - 1000.0).abs() < 1e-3);
        // older than a day drops out
        r.sample(600 + 86_400 + 60, &data(0.1, None, None), false);
        assert!(r.last24.iter().all(|x| x.at > 600));
    }

    #[test]
    fn csv_lines_read_back() {
        let x = Minute { at: 1_796_371_140, cpu: 0.253, mem: 0.5, gpu: None, rx: 1234.0, tx: 5.0, read: 0.0, write: 42.0, cpu_temp: Some(61.0), gpu_temp: None };
        let l = line(&x);
        assert_eq!(l.split(',').count(), HEADER.split(',').count());
        let y = parse(&l).unwrap();
        assert_eq!(y.at, x.at);
        assert!((y.cpu - 0.253).abs() < 0.001);
        assert_eq!(y.gpu, None);
        assert_eq!(y.cpu_temp, Some(61.0));
        assert_eq!(parse(HEADER), None);
    }

    #[test]
    fn buckets_keep_the_peaks_and_the_gaps() {
        let now = 100 * 86_400;
        let list = vec![
            Minute { at: now - 86_400 + 60, cpu: 0.2, ..Default::default() },
            Minute { at: now - 86_400 + 120, cpu: 0.9, ..Default::default() },
            Minute { at: now - 60, cpu: 0.5, ..Default::default() },
        ];
        let b = buckets(&list, now, 24, |x| Some(x.cpu));
        assert_eq!(b.len(), 24);
        assert_eq!(b[0], 0.9);
        assert_eq!(b[12], 0.0);
        assert_eq!(b[23], 0.5);
        assert_eq!(peak(&list, now, |x| Some(x.cpu)), Some((0.9, now - 86_400 + 120)));
        assert_eq!(peak(&[], now, |x| Some(x.cpu)), None);
    }
}
