//! Internet outages: when this PC had a network but could not reach the internet, or had no
//! network at all. The state comes from Windows' own connectivity check (Network List Manager, the
//! signal behind the "No internet" icon in the taskbar); Windows Stats sends no traffic for it.
//! Finished outages are kept for a week in `outages.jsonl` next to the settings.

use serde::{Deserialize, Serialize};
use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager, NLM_CONNECTIVITY_DISCONNECTED, NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV6_INTERNET};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Unknown,
    Online,
    /// a network is connected, but the internet cannot be reached (router, provider, captive portal)
    NoInternet,
    /// no network at all
    NoNetwork,
}

/// One outage, in seconds since 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outage {
    pub start: u64,
    /// 0 while it lasts
    pub end: u64,
    /// a network was there the whole time, only the internet was missing
    pub network: bool,
}

impl Outage {
    pub fn secs(&self, now: u64) -> u64 {
        (if self.end == 0 { now } else { self.end }).saturating_sub(self.start)
    }
}

/// Shorter outages are not recorded (a reconnect, a Wi-Fi roam).
const MIN_SECS: u64 = 10;
/// The connection takes a while to come back after sleep: not an outage.
const RESUME_GRACE: u64 = 60;
/// How long finished outages are kept.
const KEEP_SECS: u64 = 7 * 86_400;

#[derive(Default)]
pub struct Watch {
    nlm: Option<INetworkListManager>,
    pub state: State,
    /// the outage going on, also before it reaches MIN_SECS
    open: Option<Outage>,
    /// finished outages of the last week, oldest first
    past: Vec<Outage>,
    quiet_until: u64,
    loaded: bool,
}

impl Watch {
    /// The PC woke up: whatever was going on before is over, and the next minute does not count.
    pub fn resumed(&mut self, now: u64) {
        self.quiet_until = now + RESUME_GRACE;
        self.open = None;
    }

    /// Ask Windows for the current state and record what changed.
    pub fn tick(&mut self, now: u64) {
        if !self.loaded {
            self.loaded = true;
            self.past = load(now);
        }
        let state = self.read();
        if let Some(done) = self.observe(now, state) {
            append(&done);
        }
    }

    fn read(&mut self) -> State {
        #[cfg(debug_assertions)]
        if let Some(s) = fake_state() {
            return s;
        }
        crate::util::com_mta();
        unsafe {
            if self.nlm.is_none() {
                self.nlm = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL).ok();
            }
            let Some(nlm) = self.nlm.as_ref() else { return State::Unknown };
            match nlm.GetConnectivity() {
                Ok(c) if c.0 & (NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0) != 0 => State::Online,
                Ok(c) if c == NLM_CONNECTIVITY_DISCONNECTED => State::NoNetwork,
                Ok(_) => State::NoInternet,
                Err(_) => {
                    // the service restarted: ask for a new connection next time
                    self.nlm = None;
                    State::Unknown
                }
            }
        }
    }

    /// Record a state; returns an outage that just ended (and lasted long enough to count).
    fn observe(&mut self, now: u64, state: State) -> Option<Outage> {
        self.state = state;
        match state {
            State::Unknown => None,
            State::Online => {
                let mut done = self.open.take()?;
                done.end = now;
                if done.secs(now) < MIN_SECS {
                    return None;
                }
                self.past.push(done);
                self.past.retain(|o| now.saturating_sub(o.end) <= KEEP_SECS);
                Some(done)
            }
            State::NoInternet | State::NoNetwork => {
                if now < self.quiet_until {
                    return None;
                }
                match self.open.as_mut() {
                    Some(o) => o.network &= state == State::NoInternet,
                    None => self.open = Some(Outage { start: now, end: 0, network: state == State::NoInternet }),
                }
                None
            }
        }
    }

    /// The outage going on, once it counts.
    pub fn current(&self, now: u64) -> Option<Outage> {
        self.open.filter(|o| o.secs(now) >= MIN_SECS)
    }

    /// The last week's outages, oldest first, with the one going on at the end.
    pub fn list(&self, now: u64) -> Vec<Outage> {
        let mut out: Vec<Outage> = self.past.iter().copied().filter(|o| now.saturating_sub(o.end) <= KEEP_SECS).collect();
        out.extend(self.current(now));
        out
    }
}

fn path() -> std::path::PathBuf {
    crate::util::config_dir().join("outages.jsonl")
}

/// The last week's outages from the file; the file is rewritten without the older ones.
fn load(now: u64) -> Vec<Outage> {
    let Ok(text) = std::fs::read_to_string(path()) else { return Vec::new() };
    let all: Vec<Outage> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let keep: Vec<Outage> = all.iter().copied().filter(|o| o.end != 0 && now.saturating_sub(o.end) <= KEEP_SECS).collect();
    if keep.len() != all.len() {
        let lines: String = keep.iter().filter_map(|o| serde_json::to_string(o).ok()).map(|l| l + "\n").collect();
        let _ = std::fs::write(path(), lines);
    }
    keep
}

fn append(o: &Outage) {
    use std::io::Write;
    if let (Ok(line), Ok(mut f)) = (serde_json::to_string(o), std::fs::OpenOptions::new().create(true).append(true).open(path())) {
        let _ = writeln!(f, "{line}");
    }
}

/// Development builds only: WINDOWS_STATS_FAKE_ONLINE=<file> takes the state from the file
/// ("online", "nointernet", "nonetwork"), to try outages without unplugging anything.
#[cfg(debug_assertions)]
fn fake_state() -> Option<State> {
    let file = std::env::var("WINDOWS_STATS_FAKE_ONLINE").ok()?;
    let text = std::fs::read_to_string(file).unwrap_or_default();
    Some(match text.trim() {
        "online" => State::Online,
        "nointernet" => State::NoInternet,
        "nonetwork" => State::NoNetwork,
        _ => State::Unknown,
    })
}

/// Seconds since 1970 of the last local midnight before `now`.
pub fn day_start(now: u64) -> u64 {
    let offset = crate::util::local_offset_secs();
    let local = now as i64 + offset;
    (local - local.rem_euclid(86_400) - offset).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outages_are_recorded_once_they_last() {
        let mut w = Watch::default();
        assert_eq!(w.observe(100, State::Online), None);
        // a 5 s blip does not count
        w.observe(110, State::NoInternet);
        assert_eq!(w.current(113), None);
        assert_eq!(w.observe(115, State::Online), None);
        assert!(w.list(115).is_empty());
        // a real outage: counted while it lasts, recorded when it ends
        w.observe(200, State::NoInternet);
        assert_eq!(w.current(240).map(|o| o.secs(240)), Some(40));
        assert_eq!(w.list(240).len(), 1);
        let done = w.observe(380, State::Online).unwrap();
        assert_eq!((done.start, done.end, done.network), (200, 380, true));
        assert_eq!(w.current(380), None);
        assert_eq!(w.list(380), vec![done]);
    }

    #[test]
    fn losing_the_network_too_is_not_a_provider_outage() {
        let mut w = Watch::default();
        w.observe(0, State::NoInternet);
        w.observe(30, State::NoNetwork);
        w.observe(60, State::NoInternet);
        assert!(!w.observe(90, State::Online).unwrap().network);
    }

    #[test]
    fn waking_up_is_not_an_outage() {
        let mut w = Watch::default();
        w.observe(0, State::NoInternet);
        w.resumed(1000);
        w.observe(1010, State::NoNetwork);
        w.observe(1050, State::NoInternet);
        assert_eq!(w.observe(1055, State::Online), None);
        // after the grace a real one counts again
        w.observe(1100, State::NoInternet);
        assert!(w.observe(1200, State::Online).is_some());
    }

    #[test]
    fn old_outages_drop_out() {
        let mut w = Watch::default();
        w.observe(0, State::NoInternet);
        w.observe(60, State::Online);
        assert_eq!(w.list(60).len(), 1);
        assert!(w.list(60 + KEEP_SECS + 1).is_empty());
    }
}
