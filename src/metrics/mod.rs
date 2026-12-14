pub mod battery;
pub mod accessories;
pub mod capture;
pub mod growth;
pub mod online;
pub mod cpu;
pub mod disks;
pub mod drives;
pub mod gpu;
pub mod mem;
pub mod net;
pub mod ping;
pub mod pdh;
pub mod processes;
pub mod sensors;
pub mod smbios;

use crate::util::{pcwstr, wide};
use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

/// samples kept per history chart: a stretched chart on a vertical taskbar shows a few minutes
pub const HISTORY: usize = 360;

/// Everything the widgets and the popups read: current values, histories, hardware lists.
/// Filled by the collector thread (`Metrics`) and handed to the UI thread as a snapshot.
#[derive(Default, Clone)]
pub struct MetricsData {
    pub mem: mem::Mem,
    pub cpu_cores: Vec<f32>,
    pub cpu_total: f32,
    pub cpu_system: f32,
    pub cpu_user: f32,
    pub cpu_name: String,
    /// EfficiencyClass per displayed core; all equal on non-hybrid CPUs
    pub cpu_classes: Vec<u8>,
    /// package (socket) index per displayed core
    pub cpu_packages: Vec<u8>,
    /// true for a displayed core that is an SMT / Hyper-Threading sibling of an earlier one
    pub cpu_smt: Vec<bool>,
    /// OS index of each displayed core (display order may group P-cores first)
    pub cpu_ids: Vec<u16>,
    pub cpu_sockets: usize,
    pub cpu_history: VecDeque<f32>,
    pub mem_history: VecDeque<f32>,
    pub net_rx: f64,
    pub net_tx: f64,
    pub net_total_rx: u64,
    pub net_total_tx: u64,
    pub net_iface: String,
    pub net_ip: String,
    /// every hardware interface with its own rate (refreshed while the popup is open)
    pub net_ifaces: Vec<net::NetIface>,
    pub net_history: VecDeque<(f32, f32)>,
    /// host the latency probe targets; empty = no probe (remote machines)
    pub net_ping_host: String,
    /// ms, from the ICMP probe while the popup is open
    pub net_latency: Option<f32>,
    pub net_jitter: Option<f32>,
    pub disk_read: f64,
    pub disk_write: f64,
    pub disk_history: VecDeque<(f32, f32)>,
    pub disk_free: u64,
    pub disk_total: u64,
    pub drives: Vec<drives::Drive>,
    pub gpu: Option<f32>,
    pub gpu_history: VecDeque<f32>,
    pub gpu_name: String,
    pub gpu_adapters: Vec<gpu::AdapterInfo>,
    pub gpu_primary: Option<gpu::AdapterInfo>,
    /// physical disks with model/bus/size; rates filled while the popup is open
    pub disks: Vec<disks::PhysicalDisk>,
    pub mem_modules: Vec<smbios::MemModule>,
    pub mem_summary: Option<String>,
    /// memory channels in use, from the module locators in SMBIOS
    pub mem_channels: Option<usize>,
    pub vram_used: u64,
    pub vram_budget: u64,
    /// an integrated GPU: `vram_used` is the shared system memory it uses
    pub vram_shared: bool,
    pub vram_total: u64,
    pub accessory_batteries: Vec<accessories::AccessoryBattery>,
    pub battery: Option<battery::Battery>,
    pub battery_detail: Option<battery::BatteryDetail>,
    pub top_cpu: Vec<processes::ProcInfo>,
    pub top_mem: Vec<processes::ProcInfo>,
    pub top_io: Vec<processes::ProcInfo>,
    /// programs using the GPU (load, video memory); sampled only while the GPU panel is open
    pub top_gpu: Vec<processes::ProcInfo>,
    pub top_n: usize,
    /// memory breakdown for the popup (details only)
    pub mem_processes: u64,
    pub mem_kernel_paged: u64,
    pub mem_kernel_nonpaged: u64,
    pub mem_cache: u64,
    /// false when the PDH "GPU Engine" counters do not exist (pre-Windows 10 or no driver support)
    pub gpu_available: bool,
    /// false on machines without a battery
    pub battery_available: bool,
    /// Windows keeps the camera usage records (10 version 1903 and later); the microphone is
    /// read from the audio sessions, available everywhere
    pub camera_supported: bool,
    /// programs using the microphone / camera now, longest first; read only while an alert
    /// rule watches them (see `collector::Settings::capture`)
    pub mic_use: Vec<capture::CaptureUse>,
    pub camera_use: Vec<capture::CaptureUse>,
    /// the program whose memory grew the most, steadily, over the last hours; sampled only while
    /// the memory-growth alert rule is on
    pub mem_growth: Option<growth::Grower>,
    /// the local fixed drive with the least free space; read once a minute (disk-space alert)
    pub low_drive: Option<drives::Drive>,
    /// unexpected restarts in the last 30 days, newest first, from the System event log; read at
    /// start and every half hour (None: the log could not be read)
    pub stability: Option<Vec<crate::stability::Shutdown>>,
    /// the internet connection as Windows sees it, every 5 s
    pub net_state: online::State,
    /// internet outages of the last week, oldest first, the one going on last
    pub outages: Vec<online::Outage>,
    /// seconds the current outage has lasted (None: online, or too short to count yet)
    pub outage_secs: Option<u64>,
    /// the last 24 hours, one record per minute, oldest first (shared, not copied per sample)
    pub history: std::sync::Arc<Vec<crate::history::Minute>>,
    /// CPU package temperature where a sensor source has one (None = not available)
    pub cpu_temp: Option<f32>,
    /// current clock per displayed core, MHz; empty when unknown
    pub cpu_freq: Vec<u32>,
    /// hottest GPU, °C, from the display driver (None: no GPU reports it)
    pub gpu_temp: Option<f32>,
    pub gpu_fan_rpm: Option<u32>,
    /// readings of the LibreHardwareMonitor helper (empty when it is off or stopped)
    pub ext_sensors: Vec<crate::sensorhost::Reading>,
    pub helper: crate::sensorhost::HelperInfo,
    /// the user switched the helper on
    pub helper_enabled: bool,
    /// the helper stopped by itself and is about to be started again
    pub helper_restarting: bool,
    /// a local AI session being followed right now
    pub ai_live: Option<crate::aiwatch::Session>,
}

impl MetricsData {
    /// Take the helper's readings in: the CPU temperature only comes from there (it needs the
    /// PawnIO driver); a GPU temperature the display driver does not report may.
    pub fn apply_helper(&mut self, readings: Vec<crate::sensorhost::Reading>, info: crate::sensorhost::HelperInfo) {
        // Never promote a stopped helper's last batch into live temperatures or alerts.
        let readings = if info.running { readings } else { Vec::new() };
        let temp = |hw: &dyn Fn(&str) -> bool, names: &[&str]| -> Option<f32> {
            for n in names {
                if let Some(r) = readings.iter().find(|r| hw(&r.hw_type) && r.kind == "Temperature" && r.name == *n) {
                    return Some(r.value);
                }
            }
            readings.iter().filter(|r| hw(&r.hw_type) && r.kind == "Temperature").map(|r| r.value).fold(None, |a: Option<f32>, v| Some(a.map_or(v, |a| a.max(v))))
        };
        self.cpu_temp = temp(&|t| t == "Cpu", &["CPU Package", "Core (Tctl/Tdie)", "Core Average"]).filter(|v| *v > 0.0);
        if self.gpu_temp.is_none() {
            self.gpu_temp = temp(&|t| t.starts_with("Gpu"), &["GPU Core"]).filter(|v| *v > 0.0);
        }
        self.ext_sensors = readings;
        self.helper = info;
    }

    /// The hottest measured temperature and where it is: CPU first (what users watch), then the
    /// GPU, then the hottest disk. None when nothing on this machine reports a temperature.
    pub fn headline_temp(&self) -> Option<(&'static str, f32)> {
        if let Some(t) = self.cpu_temp {
            return Some(("CPU", t));
        }
        if let Some(t) = self.gpu_temp {
            return Some(("GPU", t));
        }
        self.disks.iter().filter_map(|d| d.temp_c).fold(None, |a: Option<f32>, t| Some(a.map_or(t, |a| a.max(t)))).map(|t| ("SSD", t))
    }

    /// What the strip's temperature widget shows, left to right: the CPU and the GPU when each
    /// reports a temperature, otherwise just the headline value (so an SSD still shows up on a
    /// machine with neither). Empty when nothing reports a temperature.
    pub fn strip_temps(&self) -> Vec<(&'static str, f32)> {
        let mut out = Vec::with_capacity(2);
        if let Some(t) = self.cpu_temp {
            out.push(("CPU", t));
        }
        if let Some(t) = self.gpu_temp {
            out.push(("GPU", t));
        }
        if out.is_empty() {
            out.extend(self.headline_temp());
        }
        out
    }

    /// Where to draw a divider in the core charts: before core i when its socket or its
    /// efficiency class differs from core i-1.
    pub fn cpu_breaks(&self) -> Vec<bool> {
        (0..self.cpu_cores.len())
            .map(|i| {
                i > 0
                    && (self.cpu_classes.get(i) != self.cpu_classes.get(i - 1)
                        || self.cpu_packages.get(i) != self.cpu_packages.get(i - 1))
            })
            .collect()
    }

    /// Average current clock in MHz over the displayed cores of `class` (None = all cores).
    pub fn cpu_clock(&self, class: Option<u8>) -> Option<u32> {
        let mut sum = 0u64;
        let mut n = 0u64;
        for (i, f) in self.cpu_freq.iter().enumerate() {
            if *f == 0 || class.map_or(false, |c| self.cpu_classes.get(i).cloned().unwrap_or(0) != c) {
                continue;
            }
            sum += *f as u64;
            n += 1;
        }
        if n > 0 {
            Some((sum / n) as u32)
        } else {
            None
        }
    }

    /// True when the CPU has cores of different efficiency classes (P/E).
    pub fn cpu_hybrid(&self) -> bool {
        self.cpu_classes.iter().any(|c| *c != self.cpu_classes[0])
    }

    /// (P-core count, E-core count, P load, E load). P = highest efficiency class.
    pub fn cpu_pe(&self) -> (usize, usize, f32, f32) {
        let top = self.cpu_classes.iter().cloned().max().unwrap_or(0);
        let mut p = (0usize, 0f32);
        let mut e = (0usize, 0f32);
        for (i, v) in self.cpu_cores.iter().enumerate() {
            if self.cpu_classes.get(i).cloned().unwrap_or(top) == top {
                p.0 += 1;
                p.1 += v;
            } else {
                e.0 += 1;
                e.1 += v;
            }
        }
        (p.0, e.0, if p.0 > 0 { p.1 / p.0 as f32 } else { 0.0 }, if e.0 > 0 { e.1 / e.0 as f32 } else { 0.0 })
    }
}

/// The Windows collectors plus the `MetricsData` they fill. Lives on the collector thread
/// (see `collector.rs`); derefs to the data.
pub struct Metrics {
    pub data: MetricsData,
    cpu: cpu::Cpu,
    net: net::Net,
    pdh: Option<pdh::Pdh>,
    gpu_dev: gpu::Gpu,
    procs: processes::Processes,
    disk_letter: String,
    /// Display order: hardware index of each displayed core (P-cores first, then E-cores).
    /// Windows numbers cores in die order, which interleaves P and E clusters on Arrow Lake.
    cpu_order: Vec<usize>,
    /// CPU load as Task Manager shows it (% Processor Utility); false = busy time only
    pub cpu_utility: bool,
    /// samples taken, to space out the slower sensor reads
    ticks: u64,
    /// sample the per-process lists without a popup (an alert rule is counting); see `watch_processes`
    watching: bool,
}

impl Deref for Metrics {
    type Target = MetricsData;
    fn deref(&self) -> &MetricsData {
        &self.data
    }
}

impl DerefMut for Metrics {
    fn deref_mut(&mut self) -> &mut MetricsData {
        &mut self.data
    }
}

impl Metrics {
    pub fn new(disk_letter: &str, top_n: usize, net_disabled: &[String], disks_disabled: &[String]) -> Self {
        let cpu = cpu::Cpu::new();
        let cores = cpu.cores.len();
        let gpu_dev = gpu::Gpu::new();
        let pdh = pdh::Pdh::new();
        let gpu_available = pdh.as_ref().map(|p| p.gpu_available()).unwrap_or(false);
        let battery_available = battery::read().is_some();
        let cpu_order: Vec<usize> = (0..cores).collect();
        let mem_modules = smbios::memory_modules();
        let mem_summary = smbios::summary(&mem_modules);
        let mem_channels = smbios::channels(&mem_modules);
        let data = MetricsData {
            cpu_name: cpu.name.clone(),
            cpu_classes: cpu.classes.clone(),
            cpu_packages: cpu.packages.clone(),
            cpu_smt: cpu.smt.clone(),
            cpu_ids: (0..cores as u16).collect(),
            cpu_sockets: cpu.packages.iter().cloned().max().map(|m| m as usize + 1).unwrap_or(1),
            gpu_name: gpu_dev.name.clone(),
            gpu_adapters: gpu_dev.adapters.clone(),
            gpu_primary: gpu_dev.primary().cloned(),
            disks: disks::with_disabled(disks::enumerate(), disks_disabled),
            mem_modules,
            mem_summary,
            mem_channels,
            vram_total: gpu_dev.vram_total,
            top_n: top_n.max(1),
            gpu_available,
            battery_available,
            camera_supported: capture::supported(),
            ..Default::default()
        };
        Self {
            data,
            cpu,
            net: net::Net::new(net_disabled),
            pdh,
            gpu_dev,
            procs: processes::Processes::new(cores, top_n),
            disk_letter: disk_letter.to_string(),
            cpu_order,
            cpu_utility: true,
            ticks: 0,
            watching: false,
        }
    }

    /// Display order of cores: hardware order, or P-cores first then E-cores.
    pub fn set_group_pe(&mut self, group: bool) {
        let n = self.cpu.cores.len();
        self.cpu_order = (0..n).collect();
        if group {
            // socket first, then P-cores before E-cores within it
            let cpu = &self.cpu;
            self.cpu_order.sort_by_key(|&i| (cpu.packages.get(i).cloned().unwrap_or(0), std::cmp::Reverse(cpu.classes.get(i).cloned().unwrap_or(0)), i));
        }
        self.data.cpu_classes = self.cpu_order.iter().map(|&i| self.cpu.classes.get(i).cloned().unwrap_or(0)).collect();
        self.data.cpu_packages = self.cpu_order.iter().map(|&i| self.cpu.packages.get(i).cloned().unwrap_or(0)).collect();
        self.data.cpu_smt = self.cpu_order.iter().map(|&i| self.cpu.smt.get(i).cloned().unwrap_or(false)).collect();
        self.data.cpu_ids = self.cpu_order.iter().map(|&i| i as u16).collect();
        self.data.cpu_cores = self.cpu_order.iter().map(|&i| self.cpu.cores.get(i).cloned().unwrap_or(0.0)).collect();
    }

    pub fn set_net_disabled(&mut self, disabled: &[String]) {
        self.net.set_disabled(disabled);
        self.data.net_ifaces = self.net.ifaces.clone();
    }

    pub fn set_disks_disabled(&mut self, disabled: &[String]) {
        self.data.disks = disks::with_disabled(std::mem::take(&mut self.data.disks), disabled);
    }

    pub fn set_top_n(&mut self, n: usize) {
        self.procs.top_n = n.max(1);
        self.data.top_n = self.procs.top_n;
    }

    /// Sample the per-process lists on every tick even without a popup, so an alert can name the
    /// program behind the load. Turning it on takes a fresh baseline unless the popup already
    /// samples them (`details`).
    pub fn watch_processes(&mut self, on: bool, details: bool) {
        if on && !self.watching && !details {
            self.procs.reset();
            self.procs.update();
        }
        self.watching = on;
    }

    /// Called when the popup opens so the first per-process sample is not garbage.
    pub fn begin_details(&mut self) {
        self.procs.reset();
        self.procs.update();
        self.update_details();
    }

    /// The interfaces changed (adapter plugged / unplugged, link up / down): re-sample now
    /// rather than on the next tick.
    pub fn refresh_net(&mut self) {
        self.net.update();
        self.net.update_details();
        let d = &mut self.data;
        d.net_iface = self.net.iface_name.clone();
        d.net_ip = self.net.iface_ip.clone();
        d.net_ifaces = self.net.ifaces.clone();
    }

    /// Video memory, drives, battery details and per-disk rates now, without the process lists
    /// (the MCP server's overview).
    pub fn refresh_details(&mut self) {
        self.update_details();
    }

    /// Video memory only (a cheap DXGI query): every sample while an AI session is watched.
    pub fn refresh_vram(&mut self) {
        self.gpu_dev.update();
        self.data.vram_used = self.gpu_dev.vram_used;
        self.data.vram_budget = self.gpu_dev.vram_budget;
        self.data.vram_shared = self.gpu_dev.vram_shared;
    }

    fn update_details(&mut self) {
        let d = &mut self.data;
        self.net.update_details();
        d.net_iface = self.net.iface_name.clone();
        d.net_ip = self.net.iface_ip.clone();
        d.net_ifaces = self.net.ifaces.clone();
        self.gpu_dev.update();
        d.vram_used = self.gpu_dev.vram_used;
        d.vram_budget = self.gpu_dev.vram_budget;
        d.vram_shared = self.gpu_dev.vram_shared;
        d.drives = drives::list();
        d.battery_detail = battery::detail();
        if let Some(p) = self.pdh.as_ref() {
            for (index, r, w) in p.per_disk() {
                if let Some(disk) = d.disks.iter_mut().find(|disk| disk.index == index) {
                    disk.read_bps = r;
                    disk.write_bps = w;
                }
            }
        }
    }

    pub fn update(&mut self, details: bool) {
        let d = &mut self.data;
        self.cpu.update();
        // one PDH collection per tick feeds CPU utility, clocks, disk and GPU
        if let Some(p) = self.pdh.as_mut() {
            p.update();
        }
        let utility = if self.cpu_utility { self.pdh.as_ref().and_then(|p| p.cpu_utility()) } else { None };
        match utility {
            Some((total, per)) if per.len() >= self.cpu_order.len() => {
                // Task Manager's figure; the system / user split of the busy time keeps its
                // proportions and is scaled to that total
                d.cpu_cores = self.cpu_order.iter().map(|&i| per.get(i).cloned().unwrap_or(0.0)).collect();
                let busy = self.cpu.system + self.cpu.user;
                let (sys, user) = if busy > 0.0 { (total * self.cpu.system / busy, total * self.cpu.user / busy) } else { (0.0, 0.0) };
                d.cpu_total = total;
                d.cpu_system = sys;
                d.cpu_user = user;
            }
            _ => {
                d.cpu_cores = self.cpu_order.iter().map(|&i| self.cpu.cores.get(i).cloned().unwrap_or(0.0)).collect();
                d.cpu_total = self.cpu.total;
                d.cpu_system = self.cpu.system;
                d.cpu_user = self.cpu.user;
            }
        }
        push(&mut d.cpu_history, d.cpu_total);

        d.mem.update();
        push(&mut d.mem_history, d.mem.pct);

        self.net.update();
        d.net_rx = self.net.rx_bps;
        d.net_tx = self.net.tx_bps;
        d.net_total_rx = self.net.total_rx;
        d.net_total_tx = self.net.total_tx;
        d.net_ifaces = self.net.ifaces.clone();
        push(&mut d.net_history, (d.net_rx as f32, d.net_tx as f32));

        if let Some(p) = self.pdh.as_ref() {
            d.gpu = p.gpu_pct;
            let raw = p.core_freqs();
            d.cpu_freq = if raw.len() >= self.cpu_order.len() { self.cpu_order.iter().map(|&i| raw.get(i).cloned().unwrap_or(0)).collect() } else { Vec::new() };
            if d.disks.iter().any(|disk| !disk.enabled) {
                // some disks are switched off: sum the per-disk counters instead of _Total
                let (mut r, mut w) = (0.0, 0.0);
                for (index, dr, dw) in p.per_disk() {
                    if let Some(disk) = d.disks.iter_mut().find(|disk| disk.index == index) {
                        disk.read_bps = dr;
                        disk.write_bps = dw;
                        if disk.enabled {
                            r += dr;
                            w += dw;
                        }
                    }
                }
                d.disk_read = r;
                d.disk_write = w;
            } else {
                d.disk_read = p.disk_read_bps;
                d.disk_write = p.disk_write_bps;
            }
        }
        push(&mut d.disk_history, (d.disk_read as f32, d.disk_write as f32));
        push(&mut d.gpu_history, d.gpu.unwrap_or(0.0));

        let path = wide(&format!("{}\\", self.disk_letter.trim_end_matches('\\')));
        let mut free = 0u64;
        let mut total = 0u64;
        if unsafe { GetDiskFreeSpaceExW(pcwstr(&path), None, Some(&mut total), Some(&mut free)) }.is_ok() {
            d.disk_free = free;
            d.disk_total = total;
        }

        d.battery = battery::read();

        // driver-reported GPU temperature: a cheap kernel query, every sample
        let gpus = sensors::gpus();
        d.gpu_temp = gpus.iter().filter_map(|g| g.temp_c).fold(None, |a: Option<f32>, t| Some(a.map_or(t, |a| a.max(t))));
        d.gpu_fan_rpm = gpus.iter().filter_map(|g| g.fan_rpm).max();
        // disk temperatures change slowly: every 10th sample (and right away for the popup)
        if self.ticks % 10 == 0 || (details && d.disks.iter().all(|x| x.ssd.is_none())) {
            for disk in d.disks.iter_mut() {
                let (t, ssd) = sensors::disk(disk.index);
                disk.temp_c = t;
                if ssd.is_some() {
                    disk.ssd = ssd;
                }
            }
        }
        self.ticks += 1;

        if details || self.watching {
            self.procs.update();
            d.top_cpu = self.procs.top_cpu.clone();
            d.top_mem = self.procs.top_mem.clone();
            d.top_io = self.procs.top_io.clone();
            d.mem_processes = self.procs.mem_total;
        }
        if details {
            if let Some(p) = self.pdh.as_mut() {
                let load = p.gpu_per_process();
                let vram = p.gpu_memory_per_process();
                d.top_gpu = processes::top_gpu(&load, &vram, &self.procs.names, self.procs.top_n);
            }
        }
        if details {
            unsafe {
                use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
                let mut pi = PERFORMANCE_INFORMATION { cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
                if GetPerformanceInfo(&mut pi, pi.cb).is_ok() {
                    let page = pi.PageSize as u64;
                    d.mem_kernel_paged = pi.KernelPaged as u64 * page;
                    d.mem_kernel_nonpaged = pi.KernelNonpaged as u64 * page;
                    d.mem_cache = pi.SystemCache as u64 * page;
                }
            }
            self.update_details();
        }
    }
}

/// Append to a bounded history.
pub fn push<T>(q: &mut VecDeque<T>, v: T) {
    if q.len() >= HISTORY {
        q.pop_front();
    }
    q.push_back(v);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(temp_c: Option<f32>) -> disks::PhysicalDisk {
        disks::PhysicalDisk {
            index: 0,
            model: "Test SSD".into(),
            bus: "NVMe",
            size: 0,
            read_bps: 0.0,
            write_bps: 0.0,
            enabled: true,
            temp_c,
            ssd: Some(true),
        }
    }

    #[test]
    fn strip_shows_cpu_and_gpu_side_by_side() {
        let mut m = MetricsData { cpu_temp: Some(48.0), gpu_temp: Some(41.0), ..Default::default() };
        m.disks.push(disk(Some(60.0)));
        assert_eq!(m.strip_temps(), vec![("CPU", 48.0), ("GPU", 41.0)]);
    }

    #[test]
    fn strip_shows_a_single_value_otherwise() {
        let mut m = MetricsData::default();
        assert!(m.strip_temps().is_empty());

        m.disks.push(disk(Some(52.0)));
        m.disks.push(disk(Some(58.0)));
        m.disks.push(disk(None));
        assert_eq!(m.strip_temps(), vec![("SSD", 58.0)]);

        m.gpu_temp = Some(41.0);
        assert_eq!(m.strip_temps(), vec![("GPU", 41.0)]);

        m.gpu_temp = None;
        m.cpu_temp = Some(48.0);
        assert_eq!(m.strip_temps(), vec![("CPU", 48.0)]);
    }
}
