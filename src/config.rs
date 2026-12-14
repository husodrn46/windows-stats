//! User configuration: %APPDATA%\WindowsStats\config.toml

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Bumped when a stored value changes meaning; `load` migrates older files.
pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// absent in files written before versioning (winstats): 0, so `sanitize` migrates them
    #[serde(default)]
    pub config_version: u32,
    /// Where the strip goes: "right" (left of the system tray), "left" (left edge of the taskbar)
    pub position: String,
    /// Extra pixels (DIP) to shift the strip away from the edge it is attached to.
    pub offset: i32,
    /// Widgets in display order.
    pub widgets: Vec<String>,
    /// Refresh interval in milliseconds.
    pub update_ms: u32,
    /// Draw a 3-letter vertical label next to chart widgets.
    pub labels: bool,
    /// Colour cpu bars by utilisation (green/yellow/red) instead of a single accent colour.
    pub utilization_colors: bool,
    /// Drive letter for the disk widget free-space readout.
    pub disk: String,
    /// Accent colour: palette name ("system", "blue", "green", ...) or hex like "#2E7CF6".
    pub accent: String,
    /// Per-module colour mode: module (cpu, gpu, mem, disk, net) -> "accent" | "utilization" | "mono" | palette name | hex.
    pub colors: BTreeMap<String, String>,
    /// Force theme: "auto" | "dark" | "light"
    pub theme: String,
    /// Popup background: "more" (thinner than the system material) | "system" | "less" | "solid"
    pub popup_opacity: String,
    /// Text size multiplier for widgets, 0.5 to 2.0 (the settings offer 0.8 to 2.0).
    pub font_scale: f32,
    /// Font family for all text, e.g. "Bahnschrift"; empty = Segoe UI Variable (Segoe UI on
    /// Windows 10). A family that is not installed falls back to the default.
    pub font_family: String,
    /// CPU load the way Task Manager shows it (% Processor Utility: busy time scaled by the
    /// current clock); false = plain busy time (% Processor Time).
    pub cpu_utility: bool,
    /// Show P-cores first, then E-cores, instead of the hardware order Windows uses.
    pub group_pe_cores: bool,
    /// Draw a divider between P and E cores in the bar chart and the popup.
    pub split_pe_cores: bool,
    /// Width of line/network/disk chart widgets in DIP: 34 | 48 | 64 | 96
    pub chart_width: u32,
    /// How history charts are drawn, on the strip and in the panels: "area" (a line over a
    /// fill) | "dots" (a grid of dots, like a small LCD).
    pub chart_style: String,
    /// Width of one core bar in the CPU bar chart: "small" | "medium" | "large"
    pub bar_width: String,
    /// Rows in the popup process lists: 5 | 8 | 10 | 15 | 20
    pub top_processes: u32,
    /// Vertical taskbar: chart widgets (by name, e.g. "cpu_line") drawn across the full width
    /// of the taskbar, which shows a longer history.
    pub stretched: Vec<String>,
    /// UI language: "auto" (Windows UI language) or a locale code such as "tr", "en".
    pub language: String,
    /// Network interfaces (by alias, e.g. "Wi-Fi") left out of the widget and the chart.
    pub net_disabled: Vec<String>,
    /// Physical disks (by model) left out of the widget and the chart.
    pub disks_disabled: Vec<String>,
    /// Series drawn in the network popup chart (clicking Download / Upload toggles them).
    pub net_chart_rx: bool,
    pub net_chart_tx: bool,
    /// Host the network popup pings for the latency and jitter rows. Empty (the default) keeps
    /// the probe off: Windows Stats sends nothing to the network unless asked to.
    pub ping_host: String,
    /// How the strip is hosted: "auto" (embedded in the taskbar), "embedded" (child of the
    /// taskbar) or "floating" (always-on-top window over the taskbar).
    pub mode: String,
    /// Threshold notifications ("[[alerts]]"); the presets are all off.
    pub alerts: Vec<crate::alerts::Rule>,
    /// Advanced sensors through the optional LibreHardwareMonitor helper process (off by default).
    pub lhm_sensors: bool,
    /// Look for a newer release on GitHub at most once a day. Absent until the user has been
    /// asked once; "Check for updates" in About works either way.
    pub update_check: Option<bool>,
    /// When the automatic check last ran (seconds since 1970; 0: never).
    pub update_last_check: u64,
    /// The newest version the user was told about, so each release is announced once.
    pub update_notified: String,
    /// The version that last ran here, so the "what's new" card shows once after an update.
    pub seen_version: String,
    /// A card once after Windows restarted without shutting down cleanly (blue screen, power loss).
    pub stability_cards: bool,
    /// The newest unexpected restart already told about (seconds since 1970; 0: none yet).
    pub stability_seen: u64,
    /// Minute history: averages once a minute in a CSV file per day (kept a week), shown as
    /// the last 24 hours in the panels.
    pub history: bool,
    /// Motion: values glide between samples, panels slide in. Also off while Windows'
    /// animation effects are off.
    pub animations: bool,
    /// Follow local AI model sessions (Ollama, llama.cpp, ...): absent until the user has been
    /// asked, the first time a model is seen.
    pub ai_watch: Option<bool>,
    /// More programs that run models, by executable name ("myrunner.exe").
    pub ai_processes: Vec<String>,
    /// At most two local Bluetooth device IDs selected for the taskbar.
    pub accessory_pins: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            position: "right".into(),
            offset: 0,
            widgets: vec![
                "cpu_bars".into(),
                "cpu_line".into(),
                "mem".into(),
                "gpu".into(),
                "net".into(),
                "disk".into(),
                "battery".into(),
            ],
            update_ms: 1000,
            labels: true,
            utilization_colors: false,
            disk: "C:".into(),
            accent: "orange".into(),
            colors: BTreeMap::new(),
            theme: "auto".into(),
            popup_opacity: "system".into(),
            font_scale: 1.0,
            font_family: String::new(),
            cpu_utility: true,
            group_pe_cores: false,
            split_pe_cores: true,
            chart_width: 34,
            chart_style: "dots".into(),
            bar_width: "small".into(),
            mode: "auto".into(),
            top_processes: 8,
            stretched: Vec::new(),
            language: "auto".into(),
            net_disabled: Vec::new(),
            disks_disabled: Vec::new(),
            net_chart_rx: true,
            net_chart_tx: true,
            ping_host: String::new(),
            alerts: crate::alerts::default_rules(),
            lhm_sensors: false,
            update_check: None,
            update_last_check: 0,
            update_notified: String::new(),
            seen_version: String::new(),
            stability_cards: true,
            stability_seen: 0,
            history: true,
            animations: true,
            ai_watch: None,
            ai_processes: Vec::new(),
            accessory_pins: Vec::new(),
        }
    }
}

/// Update intervals offered in the settings, ms.
pub const INTERVALS: &[u32] = &[500, 1000, 2000, 5000];

impl Config {
    pub fn path() -> PathBuf {
        crate::util::config_dir().join("config.toml")
    }

    /// Load the config; write a default file if none exists. A file that does not parse is kept
    /// as config.toml.bad (so a typo does not silently wipe the user's settings) and the
    /// defaults are used.
    pub fn load() -> Config {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(s) => match Self::parse(&s) {
                Ok(c) => c,
                Err(e) => {
                    crate::log!("config parse error: {e}; keeping the file as config.toml.bad, using defaults");
                    let _ = std::fs::rename(&path, path.with_extension("toml.bad"));
                    let c = Config::default();
                    c.save();
                    c
                }
            },
            Err(_) => {
                let c = Config::default();
                c.save();
                c
            }
        }
    }

    /// The stored config, or the defaults; never writes anything (command-line modes).
    pub fn load_readonly() -> Config {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| Self::parse(&s).ok()).unwrap_or_default()
    }

    /// Parse a config document and bring the values into range.
    pub fn parse(s: &str) -> Result<Config, toml::de::Error> {
        let mut c = toml::from_str::<Config>(s)?;
        c.sanitize();
        Ok(c)
    }

    /// Clamp values a hand-edited file may have put out of range.
    pub fn sanitize(&mut self) {
        if self.config_version < CONFIG_VERSION {
            // version 0 = winstats-era files: the ping went to 1.1.1.1 by default; Windows Stats
            // only pings when the user sets a host
            if self.ping_host == "1.1.1.1" {
                self.ping_host.clear();
            }
            self.config_version = CONFIG_VERSION;
        }
        if !INTERVALS.contains(&self.update_ms) {
            self.update_ms = INTERVALS.iter().copied().min_by_key(|v| v.abs_diff(self.update_ms)).unwrap_or(1000);
        }
        if !(0.5..=2.0).contains(&self.font_scale) {
            self.font_scale = 1.0;
        }
        let mut seen = std::collections::HashSet::new();
        self.accessory_pins.retain(|id| !id.is_empty() && seen.insert(id.clone()));
        self.accessory_pins.truncate(2);
        self.font_family = self.font_family.trim().chars().take(64).collect();
        self.chart_width = self.chart_width.clamp(20, 200);
        self.top_processes = self.top_processes.clamp(1, 30);
        self.offset = self.offset.clamp(-2000, 2000);
        if !matches!(self.theme.as_str(), "auto" | "dark" | "light") {
            self.theme = "auto".into();
        }
        if !matches!(self.mode.as_str(), "auto" | "embedded" | "floating") {
            self.mode = "auto".into();
        }
        if !matches!(self.position.as_str(), "right" | "left") {
            self.position = "right".into();
        }
        if !matches!(self.bar_width.as_str(), "small" | "medium" | "large") {
            self.bar_width = "small".into();
        }
        if !matches!(self.chart_style.as_str(), "area" | "dots") {
            self.chart_style = "dots".into();
        }
        if !matches!(self.popup_opacity.as_str(), "more" | "system" | "less" | "solid") {
            self.popup_opacity = "system".into();
        }
        if !self.net_chart_rx && !self.net_chart_tx {
            self.net_chart_rx = true;
        }
        // presets added in later versions (microphone, camera) appear, switched off
        for preset in crate::alerts::default_rules() {
            if !self.alerts.iter().any(|r| r.metric == preset.metric) {
                self.alerts.push(preset);
            }
        }
    }

    /// 0.3.0 took the Analog look: orange, and charts as LCD dots. A config last run by an
    /// older version that still has the old defaults (a blue accent, area charts) takes the new
    /// ones, once (`current` is the running version, which is remembered as seen afterwards).
    pub fn adopt_analog_look(&mut self, current: crate::update::Version) -> bool {
        const ANALOG: crate::update::Version = (0, 3, 0);
        let old = crate::update::parse_version(&self.seen_version).is_none_or(|v| v < ANALOG);
        if current < ANALOG || !old {
            return false;
        }
        let mut changed = false;
        if self.accent == "blue" {
            self.accent = "orange".into();
            changed = true;
        }
        if self.chart_style == "area" {
            self.chart_style = "dots".into();
            changed = true;
        }
        changed
    }

    /// Toggle a pin without replacing another device when the two-slot limit is reached.
    pub fn toggle_accessory_pin(&mut self, id: &str) {
        if self.accessory_pins.iter().any(|p| p == id) {
            self.accessory_pins.retain(|p| p != id);
        } else if !id.is_empty() && self.accessory_pins.len() < 2 {
            self.accessory_pins.push(id.to_owned());
            if !self.widgets.iter().any(|w| w == "battery") {
                self.widgets.push("battery".into());
            }
        }
    }

    /// The config as stored on disk, with a short header.
    pub fn to_document(&self) -> Result<String, toml::ser::Error> {
        let body = toml::to_string_pretty(self)?;
        let header = "# Windows Stats yapılandırması / configuration\n# widgets: cpu_bars, cpu_line, cpu_mini, cpu_ring, gpu, gpu_line, gpu_ring, mem, mem_line,\n#          mem_ring, mem_text, disk, disk_chart, net, net_chart, battery, temp, mascot\n\n";
        Ok(format!("{header}{body}"))
    }

    /// Write the config back (comments in the file are not preserved). Written to a temporary
    /// file first and moved over the old one, so a crash or power loss never leaves half a file.
    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match self.to_document() {
            Ok(doc) => {
                let tmp = path.with_extension("toml.tmp");
                let result = std::fs::write(&tmp, doc).and_then(|_| std::fs::rename(&tmp, &path));
                if let Err(e) = result {
                    crate::log!("config save failed: {e}");
                    let _ = std::fs::remove_file(&tmp);
                }
            }
            Err(e) => crate::log!("config serialize failed: {e}"),
        }
    }

    pub fn accent_color(&self) -> crate::canvas::Color {
        crate::widgets::named_color(&self.accent).unwrap_or(crate::widgets::BLUE)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn analog_look_replaces_the_old_defaults_once() {
        let old = |accent: &str, chart: &str| super::Config { seen_version: "0.2.2".into(), accent: accent.into(), chart_style: chart.into(), ..Default::default() };
        let mut c = old("blue", "area");
        assert!(!c.adopt_analog_look((0, 2, 9)), "not before 0.3.0 runs");
        assert!(c.adopt_analog_look((0, 3, 0)));
        assert_eq!((c.accent.as_str(), c.chart_style.as_str()), ("orange", "dots"));
        // a choice made in 0.3.0 or later stays, as does any other colour
        let mut c = super::Config { seen_version: "0.3.0".into(), accent: "blue".into(), chart_style: "area".into(), ..Default::default() };
        assert!(!c.adopt_analog_look((0, 3, 1)));
        let mut c = old("green", "dots");
        assert!(!c.adopt_analog_look((0, 3, 0)));
        assert_eq!(c.accent, "green");
        let mut c = old("green", "area");
        assert!(c.adopt_analog_look((0, 3, 0)));
        assert_eq!((c.accent.as_str(), c.chart_style.as_str()), ("green", "dots"));
    }

    use super::*;

    #[test]
    fn accessory_pins_migrate_and_sanitize() {
        assert!(Config::parse("labels = true").unwrap().accessory_pins.is_empty());
        let c = Config::parse("accessory_pins = ['a', '', 'a', 'b', 'c']").unwrap();
        assert_eq!(c.accessory_pins, vec!["a", "b"]);
        assert_eq!(Config::parse(&c.to_document().unwrap()).unwrap(), c);
    }

    #[test]
    fn pin_limit_and_repeated_toggle() {
        let mut c = Config::default();
        c.widgets.clear();
        for id in ["a", "b", "c"] { c.toggle_accessory_pin(id); }
        assert_eq!(c.accessory_pins, vec!["a", "b"]);
        assert_eq!(c.widgets, vec!["battery"]);
        c.toggle_accessory_pin("a");
        c.toggle_accessory_pin("c");
        assert_eq!(c.accessory_pins, vec!["b", "c"]);
        c.toggle_accessory_pin("c");
        c.toggle_accessory_pin("c");
        assert_eq!(c.accessory_pins, vec!["b", "c"]);
    }

    #[test]
    fn older_files_get_new_alert_presets_switched_off() {
        let old = "[[alerts]]\nenabled = true\nmetric = \"cpu_temp\"\nabove = true\nthreshold = 80.0\nseconds = 30\n";
        let c = Config::parse(old).unwrap();
        assert!(c.alerts[0].enabled && c.alerts[0].threshold == 80.0);
        let mic = c.alerts.iter().find(|r| r.metric == crate::alerts::Metric::MicInUse).unwrap();
        assert!(!mic.enabled);
        let disk = c.alerts.iter().find(|r| r.metric == crate::alerts::Metric::DiskFree).unwrap();
        assert!(!disk.enabled && !disk.above);
        assert_eq!(c.alerts.iter().filter(|r| r.metric == crate::alerts::Metric::CpuTemp).count(), 1);
    }

    #[test]
    fn defaults_round_trip() {
        let c = Config::default();
        let doc = c.to_document().unwrap();
        let back = Config::parse(&doc).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn defaults_are_private() {
        // nothing in the defaults talks to the network
        let c = Config::default();
        assert!(c.ping_host.is_empty());
        assert_eq!(c.update_ms, 1000);
        // the update check stays off until the user answers the one-time question
        assert_eq!(c.update_check, None);
        assert!(!crate::update::due(c.update_check, c.update_last_check, crate::update::now_secs()));
    }

    #[test]
    fn update_answer_round_trips() {
        // files written before 0.1.4 have no answer: the user is asked once
        assert_eq!(Config::parse("lhm_sensors = true\n").unwrap().update_check, None);
        for answer in [Some(true), Some(false)] {
            let c = Config { update_check: answer, update_last_check: 1_793_000_000, update_notified: "0.1.4".into(), ..Config::default() };
            let back = Config::parse(&c.to_document().unwrap()).unwrap();
            assert_eq!(back, c);
        }
    }

    #[test]
    fn old_ping_default_is_dropped() {
        let c = Config::parse("ping_host = \"1.1.1.1\"\n").unwrap();
        assert!(c.ping_host.is_empty());
        // a host chosen by the user in a current file stays
        let c = Config::parse("config_version = 1\nping_host = \"1.1.1.1\"\n").unwrap();
        assert_eq!(c.ping_host, "1.1.1.1");
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let c = Config::parse("update_ms = 1300\nfont_scale = 9.0\ntheme = \"purple\"\nchart_width = 5000\n").unwrap();
        assert_eq!(c.update_ms, 1000);
        assert_eq!(c.font_scale, 1.0);
        assert_eq!(c.theme, "auto");
        assert_eq!(c.chart_width, 200);
        let c = Config::parse("update_ms = 4000\n").unwrap();
        assert_eq!(c.update_ms, 5000);
    }

    #[test]
    fn font_settings_round_trip() {
        assert!(Config::default().font_family.is_empty());
        let c = Config::parse("font_scale = 1.75\nfont_family = \"  Bahnschrift  \"\n").unwrap();
        assert_eq!(c.font_scale, 1.75);
        assert_eq!(c.font_family, "Bahnschrift");
        let again = Config::parse(&c.to_document().unwrap()).unwrap();
        assert_eq!(again.font_family, "Bahnschrift");
        assert_eq!(again.font_scale, 1.75);
    }

    #[test]
    fn legacy_elevated_sensor_flag_is_not_persisted() {
        // Older versions offered an unsafe elevation switch. Loading that saved value
        // must not restore an administrator launch capability.
        let c = Config::parse("lhm_sensors = true\nlhm_elevated = true\n").unwrap();
        assert!(c.lhm_sensors);
        assert!(!c.to_document().unwrap().contains("lhm_elevated"));
    }

    #[test]
    fn unknown_keys_are_ignored() {
        // winstats-era remote machine settings in an old file do not break loading
        let c = Config::parse("discovery = true\nshare = false\n[remotes.pi]\nid = \"x\"\n").unwrap();
        assert_eq!(c.widgets, Config::default().widgets);
    }
}
