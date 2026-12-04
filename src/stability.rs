//! Stability record: the times this PC restarted without shutting down cleanly in the last 30
//! days, with the stop code when it was a blue screen. Windows writes Kernel-Power event 41 to the
//! System log at the next start after every such restart; reading it needs no rights and nothing
//! leaves the computer. A lookup takes a few milliseconds and runs rarely (see `collector`).

use crate::util::{pcwstr, wide};
use windows::Win32::System::EventLog::{EvtClose, EvtNext, EvtQuery, EvtRender, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRenderEventXml, EVT_HANDLE};

/// How far back the record goes.
pub const DAYS: u64 = 30;

/// One unexpected restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shutdown {
    /// seconds since 1970 (UTC) when Windows recorded it, at the next start
    pub at: u64,
    /// the bugcheck (stop) code of a blue screen; 0 when the PC lost power, froze or was switched
    /// off without shutting down
    pub stop: u32,
}

/// What a click on the stability card or the panel rows opens: Windows Reliability Monitor.
pub const RELIABILITY: &str = "windows-stats:reliability";

/// Unexpected restarts in the last `DAYS` days, newest first. None when the log can't be read.
pub fn recent() -> Option<Vec<Shutdown>> {
    let path = wide("System");
    let query = wide(&format!(
        "*[System[Provider[@Name='Microsoft-Windows-Kernel-Power'] and (EventID=41) and TimeCreated[timediff(@SystemTime) <= {}]]]",
        DAYS * 86_400_000
    ));
    unsafe {
        let q = EvtQuery(EVT_HANDLE(0), pcwstr(&path), pcwstr(&query), EvtQueryChannelPath.0 | EvtQueryReverseDirection.0).ok()?;
        let mut out = Vec::new();
        let mut batch = [0isize; 16];
        loop {
            let mut got = 0u32;
            if EvtNext(q, &mut batch, 1000, 0, &mut got).is_err() || got == 0 {
                break;
            }
            for &h in &batch[..got as usize] {
                let ev = EVT_HANDLE(h);
                if let Some(s) = render(ev).as_deref().and_then(parse) {
                    out.push(s);
                }
                let _ = EvtClose(ev);
            }
            if out.len() >= 500 {
                break;
            }
        }
        let _ = EvtClose(q);
        out.sort_by(|a, b| b.at.cmp(&a.at));
        Some(out)
    }
}

/// The event as XML.
unsafe fn render(ev: EVT_HANDLE) -> Option<String> {
    let (mut used, mut props) = (0u32, 0u32);
    let _ = EvtRender(EVT_HANDLE(0), ev, EvtRenderEventXml.0, 0, None, &mut used, &mut props);
    if used == 0 || used > 1 << 20 {
        return None;
    }
    let mut buf = vec![0u16; used as usize / 2 + 1];
    EvtRender(EVT_HANDLE(0), ev, EvtRenderEventXml.0, (buf.len() * 2) as u32, Some(buf.as_mut_ptr().cast()), &mut used, &mut props).ok()?;
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let i = s.find(from)? + from.len();
    let j = s[i..].find(to)? + i;
    Some(&s[i..j])
}

/// Time and stop code out of a Kernel-Power 41 event's XML.
fn parse(xml: &str) -> Option<Shutdown> {
    let time = between(xml, "SystemTime='", "'").or_else(|| between(xml, "SystemTime=\"", "\""))?;
    let at = iso_secs(time)?;
    let stop = between(xml, "Name='BugcheckCode'>", "<")
        .or_else(|| between(xml, "Name=\"BugcheckCode\">", "<"))
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0) as u32;
    Some(Shutdown { at, stop })
}

/// "2026-12-04T07:59:50.1234567Z" (UTC) to seconds since 1970.
fn iso_secs(t: &str) -> Option<u64> {
    let num = |a: usize, b: usize| t.get(a..b).and_then(|s| s.parse::<i64>().ok());
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // days from 1970-01-01 (proleptic Gregorian)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// The usual name of a stop code ("KERNEL_SECURITY_CHECK_FAILURE"), for the common ones.
pub fn stop_name(code: u32) -> Option<&'static str> {
    Some(match code & 0x0FFF_FFFF {
        0x0A => "IRQL_NOT_LESS_OR_EQUAL",
        0x19 => "BAD_POOL_HEADER",
        0x1A => "MEMORY_MANAGEMENT",
        0x1E => "KMODE_EXCEPTION_NOT_HANDLED",
        0x3B => "SYSTEM_SERVICE_EXCEPTION",
        0x50 => "PAGE_FAULT_IN_NONPAGED_AREA",
        0x7E => "SYSTEM_THREAD_EXCEPTION_NOT_HANDLED",
        0x7F => "UNEXPECTED_KERNEL_MODE_TRAP",
        0x9F => "DRIVER_POWER_STATE_FAILURE",
        0xC2 => "BAD_POOL_CALLER",
        0xD1 => "DRIVER_IRQL_NOT_LESS_OR_EQUAL",
        0xEF => "CRITICAL_PROCESS_DIED",
        0x101 => "CLOCK_WATCHDOG_TIMEOUT",
        0x116 => "VIDEO_TDR_FAILURE",
        0x124 => "WHEA_UNCORRECTABLE_ERROR",
        0x133 => "DPC_WATCHDOG_VIOLATION",
        0x139 => "KERNEL_SECURITY_CHECK_FAILURE",
        0x154 => "UNEXPECTED_STORE_EXCEPTION",
        0x1E0 | 0x1C8 => "MANUALLY_INITIATED_CRASH",
        _ => return None,
    })
}

/// "0x139 (KERNEL_SECURITY_CHECK_FAILURE)", or just "0x9C" for an uncommon code.
pub fn stop_text(code: u32) -> String {
    match stop_name(code) {
        Some(name) => format!("0x{code:X} ({name})"),
        None => format!("0x{code:X}"),
    }
}

/// The restart to tell about once: the newest one, if it is newer than `seen`. On the first run
/// (`seen` 0) only one from the last day counts, so older ones are not announced as news.
pub fn to_report(list: &[Shutdown], seen: u64, now: u64) -> Option<Shutdown> {
    let newest = *list.first()?;
    if seen == 0 {
        (now.saturating_sub(newest.at) <= 86_400).then_some(newest)
    } else {
        (newest.at > seen).then_some(newest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='Microsoft-Windows-Kernel-Power' Guid='{331c3b3a-2005-44c2-ac5e-77220c37d6b4}'/><EventID>41</EventID><TimeCreated SystemTime='2026-12-04T07:59:50.1234567Z'/></System><EventData><Data Name='BugcheckCode'>313</Data><Data Name='BugcheckParameter1'>0x1d</Data><Data Name='SleepInProgress'>0</Data></EventData></Event>";

    #[test]
    fn reads_time_and_stop_code() {
        let s = parse(XML).unwrap();
        assert_eq!(s.stop, 0x139);
        // 2026-12-04 07:59:50 UTC
        assert_eq!(s.at, 1_796_371_190);
        let none = XML.replace(">313<", ">0<");
        assert_eq!(parse(&none).unwrap().stop, 0);
        assert_eq!(parse("<Event/>"), None);
    }

    #[test]
    fn dates_convert() {
        assert_eq!(iso_secs("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_secs("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(iso_secs("2024-02-29T12:00:00.5Z"), Some(1_709_208_000));
        assert_eq!(iso_secs("garbage"), None);
    }

    #[test]
    fn stop_codes_are_named() {
        assert_eq!(stop_text(0x139), "0x139 (KERNEL_SECURITY_CHECK_FAILURE)");
        assert_eq!(stop_text(0x1000_007E), "0x1000007E (SYSTEM_THREAD_EXCEPTION_NOT_HANDLED)");
        assert_eq!(stop_text(0x9C), "0x9C");
    }

    #[test]
    fn each_restart_is_reported_once() {
        let day = 86_400;
        let now = 100 * day;
        let list = vec![Shutdown { at: now - 3600, stop: 0x139 }, Shutdown { at: now - 5 * day, stop: 0 }];
        // first run: a restart from the last hour is news, one from five days ago is not
        assert_eq!(to_report(&list, 0, now), Some(list[0]));
        assert_eq!(to_report(&list[1..], 0, now), None);
        // later runs: only something newer than what was already told
        assert_eq!(to_report(&list, now - 3600, now), None);
        assert_eq!(to_report(&list, now - 2 * day, now), Some(list[0]));
        assert_eq!(to_report(&[], 0, now), None);
    }
}
