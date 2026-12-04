//! Per-process CPU and memory through NtQuerySystemInformation(SystemProcessInformation).
//! Only sampled while the popup is open.

use std::collections::HashMap;
use std::time::Instant;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *const u16,
}

/// Leading part of SYSTEM_PROCESS_INFORMATION (x64 layout); we never read past `working_set_size`.
#[repr(C)]
struct SystemProcessInformation {
    next_entry_offset: u32,
    number_of_threads: u32,
    working_set_private_size: i64,
    hard_fault_count: u32,
    number_of_threads_high_watermark: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_name: UnicodeString,
    base_priority: i32,
    unique_process_id: usize,
    inherited_from_unique_process_id: usize,
    handle_count: u32,
    session_id: u32,
    unique_process_key: usize,
    peak_virtual_size: usize,
    virtual_size: usize,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_page_count: usize,
    read_operation_count: i64,
    write_operation_count: i64,
    other_operation_count: i64,
    read_transfer_count: i64,
    write_transfer_count: i64,
    other_transfer_count: i64,
}

/// One process of a snapshot, as the AI session watch needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// kernel + user time, 100 ns units
    pub cpu_time: i64,
    /// private working set, bytes
    pub private: u64,
    /// committed private memory (Task Manager's "commit size"), bytes: grows with a leak even
    /// when Windows trims the working set
    pub commit: u64,
}

/// Every process now (one NtQuerySystemInformation call into `buf`, grown as needed).
pub fn entries(buf: &mut Vec<u8>) -> Vec<Entry> {
    if buf.is_empty() {
        buf.resize(512 * 1024, 0);
    }
    let mut ok = false;
    for _ in 0..4 {
        let mut ret = 0u32;
        let status = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut ret) };
        if status.is_ok() {
            ok = true;
            break;
        }
        let want = (ret as usize).max(buf.len() * 2);
        buf.resize(want + 64 * 1024, 0);
    }
    let mut out = Vec::new();
    if !ok {
        return out;
    }
    let mut off = 0usize;
    loop {
        if off + std::mem::size_of::<SystemProcessInformation>() > buf.len() {
            break;
        }
        let p = unsafe { &*(buf.as_ptr().add(off) as *const SystemProcessInformation) };
        let pid = p.unique_process_id as u32;
        if pid != 0 && !p.image_name.buffer.is_null() && p.image_name.length > 0 {
            let s = unsafe { std::slice::from_raw_parts(p.image_name.buffer, (p.image_name.length / 2) as usize) };
            out.push(Entry {
                pid,
                parent: p.inherited_from_unique_process_id as u32,
                name: String::from_utf16_lossy(s),
                cpu_time: p.kernel_time + p.user_time,
                private: p.working_set_private_size.max(0) as u64,
                commit: p.private_page_count as u64,
            });
        }
        if p.next_entry_offset == 0 {
            break;
        }
        off += p.next_entry_offset as usize;
    }
    out
}

#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    /// 0..1 of the whole machine
    pub cpu: f32,
    /// private working set, bytes
    pub mem: u64,
    /// read + write transfer, bytes/s (all I/O the process does: files, pipes, sockets)
    pub io: f64,
    /// 0..1 of the GPU (its busiest engine type), filled for the GPU panel only
    pub gpu: f32,
    /// video memory in use, bytes (dedicated, or shared on an integrated GPU); GPU panel only
    pub vram: u64,
}

pub struct Processes {
    /// (pid, create time) -> (cpu time, read+write transfer bytes)
    prev: HashMap<(u32, i64), (i64, i64)>,
    prev_at: Option<Instant>,
    buf: Vec<u8>,
    cores: usize,
    /// rows per list
    pub top_n: usize,
    pub top_cpu: Vec<ProcInfo>,
    pub top_mem: Vec<ProcInfo>,
    pub top_io: Vec<ProcInfo>,
    /// sum of every process's private working set, bytes
    pub mem_total: u64,
    /// pid -> name of the last sample (for lists built from other sources, such as the GPU)
    pub names: HashMap<u32, String>,
}

impl Processes {
    pub fn new(cores: usize, top_n: usize) -> Self {
        Self {
            prev: HashMap::new(),
            prev_at: None,
            buf: vec![0; 512 * 1024],
            cores: cores.max(1),
            top_n: top_n.max(1),
            top_cpu: Vec::new(),
            top_mem: Vec::new(),
            top_io: Vec::new(),
            mem_total: 0,
            names: HashMap::new(),
        }
    }

    pub fn reset(&mut self) {
        self.prev.clear();
        self.prev_at = None;
    }

    fn query(&mut self) -> bool {
        for _ in 0..4 {
            let mut ret = 0u32;
            let status = unsafe {
                NtQuerySystemInformation(SystemProcessInformation, self.buf.as_mut_ptr() as *mut _, self.buf.len() as u32, &mut ret)
            };
            if status.is_ok() {
                return true;
            }
            // STATUS_INFO_LENGTH_MISMATCH: grow and retry
            let want = (ret as usize).max(self.buf.len() * 2);
            self.buf.resize(want + 64 * 1024, 0);
        }
        false
    }

    pub fn update(&mut self) {
        if !self.query() {
            return;
        }
        let now = Instant::now();
        let dt = self.prev_at.map(|t| now.duration_since(t).as_secs_f64()).unwrap_or(0.0);
        let mut cur: HashMap<(u32, i64), (i64, i64)> = HashMap::new();
        let mut all: Vec<ProcInfo> = Vec::new();
        let mut off = 0usize;
        loop {
            if off + std::mem::size_of::<SystemProcessInformation>() > self.buf.len() {
                break;
            }
            let p = unsafe { &*(self.buf.as_ptr().add(off) as *const SystemProcessInformation) };
            let pid = p.unique_process_id as u32;
            let name = if p.image_name.buffer.is_null() || p.image_name.length == 0 {
                if pid == 0 { "System Idle".to_string() } else { "System".to_string() }
            } else {
                let s = unsafe { std::slice::from_raw_parts(p.image_name.buffer, (p.image_name.length / 2) as usize) };
                String::from_utf16_lossy(s)
            };
            let t = p.kernel_time + p.user_time;
            let xfer = p.read_transfer_count.saturating_add(p.write_transfer_count);
            let key = (pid, p.create_time);
            let (cpu, io) = match (self.prev.get(&key), dt > 0.0) {
                (Some((pt, px)), true) => (
                    ((t - pt) as f64 / 1e7 / dt / self.cores as f64).clamp(0.0, 1.0) as f32,
                    ((xfer - px).max(0) as f64 / dt),
                ),
                _ => (0.0, 0.0),
            };
            cur.insert(key, (t, xfer));
            if pid != 0 {
                all.push(ProcInfo { pid, name, cpu, mem: p.working_set_private_size.max(0) as u64, io, gpu: 0.0, vram: 0 });
            }
            if p.next_entry_offset == 0 {
                break;
            }
            off += p.next_entry_offset as usize;
        }
        self.prev = cur;
        self.prev_at = Some(now);

        self.mem_total = all.iter().map(|p| p.mem).sum();
        self.names = all.iter().map(|p| (p.pid, p.name.clone())).collect();
        // merge same-name processes (browser tabs etc.) into one row per app
        let mut merged: HashMap<String, ProcInfo> = HashMap::new();
        for p in all {
            let e = merged.entry(p.name.clone()).or_insert(ProcInfo { pid: p.pid, name: p.name.clone(), cpu: 0.0, mem: 0, io: 0.0, gpu: 0.0, vram: 0 });
            e.cpu += p.cpu;
            e.mem += p.mem;
            e.io += p.io;
        }
        let n = self.top_n;
        let mut v: Vec<ProcInfo> = merged.into_values().collect();
        v.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
        self.top_cpu = v.iter().take(n).cloned().collect();
        v.sort_by(|a, b| b.mem.cmp(&a.mem));
        self.top_mem = v.iter().take(n).cloned().collect();
        v.sort_by(|a, b| b.io.partial_cmp(&a.io).unwrap_or(std::cmp::Ordering::Equal));
        self.top_io = v.iter().filter(|p| p.io > 0.0).take(n).cloned().collect();
    }
}

/// The programs using the GPU: per-process GPU load (0..1) and video memory merged with the
/// process names, one row per program name, busiest first; at most `n`.
pub fn top_gpu(load: &[(u32, f32)], vram: &[(u32, u64)], names: &HashMap<u32, String>, n: usize) -> Vec<ProcInfo> {
    let mut merged: HashMap<String, ProcInfo> = HashMap::new();
    let mut add = |pid: u32, gpu: f32, mem: u64| {
        let Some(name) = names.get(&pid) else { return };
        let e = merged.entry(name.clone()).or_insert(ProcInfo { pid, name: name.clone(), cpu: 0.0, mem: 0, io: 0.0, gpu: 0.0, vram: 0 });
        e.gpu = (e.gpu + gpu).min(1.0);
        e.vram += mem;
    };
    for &(pid, g) in load {
        add(pid, g, 0);
    }
    for &(pid, m) in vram {
        add(pid, 0.0, m);
    }
    let mut v: Vec<ProcInfo> = merged.into_values().filter(|p| p.gpu >= 0.005 || p.vram >= 16 << 20).collect();
    v.sort_by(|a, b| b.gpu.partial_cmp(&a.gpu).unwrap_or(std::cmp::Ordering::Equal).then(b.vram.cmp(&a.vram)));
    v.truncate(n);
    v
}

/// Terminate `pid` (the kill button in the popup). False when Windows refuses: system processes
/// and processes of other users need elevation.
pub fn kill(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let ok = TerminateProcess(h, 1).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

#[cfg(test)]
mod gpu_tests {
    use super::*;

    #[test]
    fn gpu_rows_merge_by_program_and_skip_idle_ones() {
        let names: HashMap<u32, String> = [(1, "game.exe".to_string()), (2, "chrome.exe".to_string()), (3, "chrome.exe".to_string()), (4, "idle.exe".to_string())].into();
        let load = vec![(1, 0.62), (2, 0.05), (3, 0.04), (4, 0.001), (99, 0.5)];
        let vram = vec![(1, 2 << 30), (2, 300 << 20), (4, 1 << 20)];
        let rows = top_gpu(&load, &vram, &names, 5);
        // an unknown pid (gone) and an idle program are left out; chrome's two processes are one row
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["game.exe", "chrome.exe"]);
        assert!((rows[1].gpu - 0.09).abs() < 1e-6);
        assert_eq!(rows[0].vram, 2 << 30);
        assert_eq!(rows[1].vram, 300 << 20);
        assert_eq!(top_gpu(&load, &vram, &names, 1).len(), 1);
    }
}
