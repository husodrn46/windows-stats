//! Performance-counter based metrics: disk throughput, GPU utilisation (the same "GPU Engine"
//! counters Task Manager reads) and CPU utility (Task Manager's CPU figure on Windows 10/11:
//! busy time scaled by the current clock, so turbo and power saving are accounted for).

use crate::util::{pcwstr, wide};
use std::collections::HashMap;
use windows::Win32::System::Performance::*;

pub struct Pdh {
    query: isize,
    disk_read: isize,
    disk_write: isize,
    gpu: Option<isize>,
    /// per-instance "PhysicalDisk(*)" counters for the popup
    disk_read_all: Option<isize>,
    disk_write_all: Option<isize>,
    /// "Processor Information(*)": current performance in % of the base clock, and the base clock
    cpu_perf: Option<isize>,
    cpu_base: Option<isize>,
    /// "% Processor Utility", total and per logical processor
    cpu_util_total: Option<isize>,
    cpu_util_all: Option<isize>,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    /// None when GPU counters are unavailable (VMs, old drivers).
    pub gpu_pct: Option<f32>,
    /// "GPU Process Memory(*)" (dedicated, shared) in a query of its own, opened the first time
    /// the GPU panel asks and collected only then
    gpu_mem: Option<(isize, isize, isize)>,
}

impl Pdh {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut query = 0isize;
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let add = |path: &str| -> Option<isize> {
                let mut c = 0isize;
                let p = wide(path);
                if PdhAddEnglishCounterW(query, pcwstr(&p), 0, &mut c) == 0 { Some(c) } else { None }
            };
            let disk_read = add(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec")?;
            let disk_write = add(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec")?;
            let disk_read_all = add(r"\PhysicalDisk(*)\Disk Read Bytes/sec");
            let disk_write_all = add(r"\PhysicalDisk(*)\Disk Write Bytes/sec");
            let cpu_perf = add(r"\Processor Information(*)\% Processor Performance");
            let cpu_base = add(r"\Processor Information(*)\Processor Frequency");
            let cpu_util_total = add(r"\Processor Information(_Total)\% Processor Utility");
            let cpu_util_all = add(r"\Processor Information(*)\% Processor Utility");
            let gpu = add(r"\GPU Engine(*)\Utilization Percentage");
            if gpu.is_none() {
                crate::log!("GPU Engine counters unavailable; gpu widget will show --");
            }
            let _ = PdhCollectQueryData(query);
            Some(Self { query, disk_read, disk_write, gpu, disk_read_all, disk_write_all, cpu_perf, cpu_base, cpu_util_total, cpu_util_all, disk_read_bps: 0.0, disk_write_bps: 0.0, gpu_pct: None, gpu_mem: None })
        }
    }

    pub fn gpu_available(&self) -> bool {
        self.gpu.is_some()
    }

    /// GPU load per process id (0..1): per process, the busiest engine type, the same way the
    /// total is counted (instances look like "pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D").
    pub fn gpu_per_process(&self) -> Vec<(u32, f32)> {
        let Some(g) = self.gpu else { return Vec::new() };
        let mut per: HashMap<(u32, String), f64> = HashMap::new();
        for (name, v) in Self::array(g) {
            if let Some(pid) = instance_pid(&name) {
                let engtype = name.rsplit("engtype_").next().unwrap_or("").to_string();
                *per.entry((pid, engtype)).or_default() += v;
            }
        }
        let mut out: HashMap<u32, f64> = HashMap::new();
        for ((pid, _), v) in per {
            let e = out.entry(pid).or_default();
            *e = e.max(v);
        }
        out.into_iter().map(|(pid, v)| (pid, (v / 100.0).clamp(0.0, 1.0) as f32)).collect()
    }

    /// Video memory per process id: dedicated, or shared when nothing uses dedicated memory (an
    /// integrated GPU). Collected only when called (the GPU panel is open).
    pub fn gpu_memory_per_process(&mut self) -> Vec<(u32, u64)> {
        if self.gpu.is_none() {
            return Vec::new();
        }
        if self.gpu_mem.is_none() {
            unsafe {
                let mut q = 0isize;
                if PdhOpenQueryW(None, 0, &mut q) != 0 {
                    return Vec::new();
                }
                let (mut d, mut s) = (0isize, 0isize);
                let (pd, ps) = (wide(r"\GPU Process Memory(*)\Dedicated Usage"), wide(r"\GPU Process Memory(*)\Shared Usage"));
                if PdhAddEnglishCounterW(q, pcwstr(&pd), 0, &mut d) != 0 || PdhAddEnglishCounterW(q, pcwstr(&ps), 0, &mut s) != 0 {
                    PdhCloseQuery(q);
                    return Vec::new();
                }
                self.gpu_mem = Some((q, d, s));
            }
        }
        let Some((q, d, s)) = self.gpu_mem else { return Vec::new() };
        if unsafe { PdhCollectQueryData(q) } != 0 {
            return Vec::new();
        }
        let sum = |c: isize| {
            let mut m: HashMap<u32, u64> = HashMap::new();
            for (name, v) in Self::array(c) {
                if let Some(pid) = instance_pid(&name) {
                    *m.entry(pid).or_default() += v.max(0.0) as u64;
                }
            }
            m
        };
        let dedicated = sum(d);
        let pick = if dedicated.values().any(|&v| v > 0) { dedicated } else { sum(s) };
        pick.into_iter().collect()
    }

    /// Formatted values of an instance array counter as (instance name, value).
    pub(crate) fn array(counter: isize) -> Vec<(String, f64)> {
        unsafe {
            let mut size = 0u32;
            let mut count = 0u32;
            let r = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if r != PDH_MORE_DATA || size == 0 {
                return Vec::new();
            }
            let mut buf = vec![0u8; size as usize];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|it| it.FmtValue.CStatus == 0)
                .map(|it| (it.szName.to_string().unwrap_or_default(), it.FmtValue.Anonymous.doubleValue))
                .collect()
        }
    }

    /// Per physical disk (PhysicalDriveN index) read and write bytes/s, from instances like "0 C:".
    pub fn per_disk(&self) -> Vec<(u32, f64, f64)> {
        let (Some(r), Some(w)) = (self.disk_read_all, self.disk_write_all) else { return Vec::new() };
        let index_of = |name: &str| -> Option<u32> { name.split_whitespace().next()?.parse().ok() };
        let mut out: Vec<(u32, f64, f64)> = Vec::new();
        for (name, v) in Self::array(r) {
            if let Some(i) = index_of(&name) {
                out.push((i, v, 0.0));
            }
        }
        for (name, v) in Self::array(w) {
            if let Some(i) = index_of(&name) {
                if let Some(e) = out.iter_mut().find(|e| e.0 == i) {
                    e.2 = v;
                } else {
                    out.push((i, 0.0, v));
                }
            }
        }
        out.sort_by_key(|e| e.0);
        out
    }

    /// Current clock per logical processor in MHz (base clock x performance), the way Task
    /// Manager computes it; instances are "group,index".
    pub fn core_freqs(&self) -> Vec<u32> {
        let (Some(p), Some(b)) = (self.cpu_perf, self.cpu_base) else { return Vec::new() };
        let index_of = |name: &str| -> Option<usize> {
            let (g, i) = name.split_once(',')?;
            let g: usize = g.parse().ok()?;
            let i: usize = i.parse().ok()?;
            Some(g * 64 + i)
        };
        let mut base: Vec<(usize, f64)> = Self::array(b).into_iter().filter_map(|(n, v)| index_of(&n).map(|i| (i, v))).collect();
        let perf: Vec<(usize, f64)> = Self::array(p).into_iter().filter_map(|(n, v)| index_of(&n).map(|i| (i, v))).collect();
        base.sort_by_key(|e| e.0);
        base.iter()
            .map(|(i, mhz)| {
                let pf = perf.iter().find(|e| e.0 == *i).map(|e| e.1).unwrap_or(100.0);
                (mhz * pf / 100.0).round().max(0.0) as u32
            })
            .collect()
    }

    /// Task Manager's CPU load: (total, per logical processor by OS index), 0..1 each, capped at
    /// 100% like Task Manager does (utility can pass 100% while the clock is above base).
    pub fn cpu_utility(&self) -> Option<(f32, Vec<f32>)> {
        let total = Self::value(self.cpu_util_total?)?;
        let index_of = |name: &str| -> Option<usize> {
            let (g, i) = name.split_once(',')?;
            Some(g.parse::<usize>().ok()? * 64 + i.parse::<usize>().ok()?)
        };
        let mut per: Vec<(usize, f64)> = self.cpu_util_all.map(Self::array).unwrap_or_default().into_iter().filter_map(|(n, v)| index_of(&n).map(|i| (i, v))).collect();
        per.sort_by_key(|e| e.0);
        let n = per.last().map(|e| e.0 + 1).unwrap_or(0);
        let mut cores = vec![0f32; n];
        for (i, v) in per {
            cores[i] = (v / 100.0).clamp(0.0, 1.0) as f32;
        }
        Some(((total / 100.0).clamp(0.0, 1.0) as f32, cores))
    }

    fn value(counter: isize) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let r = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut v) };
        if r == 0 { Some(unsafe { v.Anonymous.doubleValue }) } else { None }
    }

    /// Task Manager style: sum utilisation per engine type, report the busiest engine type.
    fn gpu_value(counter: isize) -> Option<f32> {
        unsafe {
            let mut size = 0u32;
            let mut count = 0u32;
            let r = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if r != PDH_MORE_DATA || size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            let r = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items));
            if r != 0 {
                return None;
            }
            let slice = std::slice::from_raw_parts(items, count as usize);
            let mut per_type: HashMap<String, f64> = HashMap::new();
            for it in slice {
                if it.FmtValue.CStatus != 0 {
                    continue;
                }
                let name = it.szName.to_string().unwrap_or_default();
                let engtype = name.rsplit("engtype_").next().unwrap_or("").to_string();
                *per_type.entry(engtype).or_default() += it.FmtValue.Anonymous.doubleValue;
            }
            per_type.values().cloned().fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))))
                .map(|v| (v / 100.0).clamp(0.0, 1.0) as f32)
        }
    }

    pub fn update(&mut self) {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return;
            }
        }
        if let Some(v) = Self::value(self.disk_read) {
            self.disk_read_bps = v;
        }
        if let Some(v) = Self::value(self.disk_write) {
            self.disk_write_bps = v;
        }
        if let Some(g) = self.gpu {
            self.gpu_pct = Self::gpu_value(g).or(self.gpu_pct);
        }
    }
}

/// The process id in a GPU counter instance name ("pid_1234_luid_...").
fn instance_pid(name: &str) -> Option<u32> {
    name.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

impl Drop for Pdh {
    fn drop(&mut self) {
        unsafe {
            if let Some((q, _, _)) = self.gpu_mem {
                PdhCloseQuery(q);
            }
            PdhCloseQuery(self.query);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::instance_pid;

    #[test]
    fn process_ids_come_out_of_gpu_instance_names() {
        assert_eq!(instance_pid("pid_14708_luid_0x00000000_0x0000F6A1_phys_0_eng_0_engtype_3D"), Some(14708));
        assert_eq!(instance_pid("pid_4_luid_0x0_0x1_phys_0"), Some(4));
        assert_eq!(instance_pid("luid_0x0_0x1_phys_0"), None);
        assert_eq!(instance_pid("pid_x_luid"), None);
    }
}
