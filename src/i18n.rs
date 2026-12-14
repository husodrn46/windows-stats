//! UI strings. Every locale lives in `locales/<code>.toml` (embedded at build time); keys are
//! `section.key`. Missing keys fall back to English. The language comes from the config or, for
//! "auto", from the Windows UI language.

use std::cell::RefCell;
use std::collections::HashMap;

/// (code, autonym, embedded TOML). The order is the order of the Language menu.
pub const LOCALES: &[(&str, &str, &str)] = &[
    ("en", "English", include_str!("../locales/en.toml")),
    ("en-GB", "English (UK)", include_str!("../locales/en-GB.toml")),
    ("bg", "Български", include_str!("../locales/bg.toml")),
    ("cs", "Čeština", include_str!("../locales/cs.toml")),
    ("da", "Dansk", include_str!("../locales/da.toml")),
    ("de", "Deutsch", include_str!("../locales/de.toml")),
    ("de-CH", "Deutsch (Schweiz)", include_str!("../locales/de-CH.toml")),
    ("el", "Ελληνικά", include_str!("../locales/el.toml")),
    ("es", "Español", include_str!("../locales/es.toml")),
    ("et", "Eesti", include_str!("../locales/et.toml")),
    ("fr", "Français", include_str!("../locales/fr.toml")),
    ("fr-CA", "Français (Canada)", include_str!("../locales/fr-CA.toml")),
    ("hu", "Magyar", include_str!("../locales/hu.toml")),
    ("id", "Bahasa Indonesia", include_str!("../locales/id.toml")),
    ("it", "Italiano", include_str!("../locales/it.toml")),
    ("ja", "日本語", include_str!("../locales/ja.toml")),
    ("ko", "한국어", include_str!("../locales/ko.toml")),
    ("lt", "Lietuvių", include_str!("../locales/lt.toml")),
    ("lv", "Latviešu", include_str!("../locales/lv.toml")),
    ("nb", "Norsk bokmål", include_str!("../locales/nb.toml")),
    ("nl", "Nederlands", include_str!("../locales/nl.toml")),
    ("pl", "Polski", include_str!("../locales/pl.toml")),
    ("pt", "Português", include_str!("../locales/pt.toml")),
    ("ro", "Română", include_str!("../locales/ro.toml")),
    ("ru", "Русский", include_str!("../locales/ru.toml")),
    ("sr", "Српски", include_str!("../locales/sr.toml")),
    ("sv", "Svenska", include_str!("../locales/sv.toml")),
    ("tr", "Türkçe", include_str!("../locales/tr.toml")),
    ("uk", "Українська", include_str!("../locales/uk.toml")),
    ("vi", "Tiếng Việt", include_str!("../locales/vi.toml")),
    ("zh", "简体中文", include_str!("../locales/zh.toml")),
    ("zh-Hant", "繁體中文", include_str!("../locales/zh-Hant.toml")),
];

thread_local! {
    static TABLE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static FALLBACK: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static CURRENT: RefCell<String> = RefCell::new(String::from("en"));
}

fn flatten(prefix: &str, v: &toml::Value, out: &mut HashMap<String, String>) {
    match v {
        toml::Value::Table(t) => {
            for (k, v) in t {
                let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten(&key, v, out);
            }
        }
        toml::Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        other => {
            out.insert(prefix.to_string(), other.to_string());
        }
    }
}

fn parse(code: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Some((_, _, text)) = LOCALES.iter().find(|(c, _, _)| *c == code) {
        // a whole document is a table (toml 0.9 parses `Value` as a single value expression)
        match text.parse::<toml::Table>() {
            Ok(t) => flatten("", &toml::Value::Table(t), &mut out),
            Err(e) => crate::log!("locale {code}: parse error: {e}"),
        }
    }
    out
}

/// Windows UI language -> locale code, or "en".
pub fn detect() -> &'static str {
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    let primary = id & 0x3FF;
    let sub = id >> 10;
    match primary {
        0x09 => {
            if sub == 2 { "en-GB" } else { "en" }
        }
        0x07 => {
            if sub == 2 { "de-CH" } else { "de" }
        }
        0x0C => {
            if sub == 3 { "fr-CA" } else { "fr" }
        }
        0x04 => match sub {
            1 | 3 | 5 => "zh-Hant",
            _ => "zh",
        },
        0x02 => "bg",
        0x05 => "cs",
        0x06 => "da",
        0x08 => "el",
        0x0A => "es",
        0x25 => "et",
        0x0E => "hu",
        0x21 => "id",
        0x10 => "it",
        0x11 => "ja",
        0x12 => "ko",
        0x27 => "lt",
        0x26 => "lv",
        0x14 => "nb",
        0x13 => "nl",
        0x15 => "pl",
        0x16 => "pt",
        0x18 => "ro",
        0x19 => "ru",
        0x1A => "sr",
        0x1D => "sv",
        0x1F => "tr",
        0x22 => "uk",
        0x2A => "vi",
        _ => "en",
    }
}

/// Activate a locale ("auto" picks the Windows UI language).
pub fn set_language(code: &str) {
    let code = if code == "auto" || code.is_empty() { detect() } else { code };
    let code = if LOCALES.iter().any(|(c, _, _)| *c == code) { code } else { "en" };
    FALLBACK.with(|f| {
        if f.borrow().is_empty() {
            *f.borrow_mut() = parse("en");
        }
    });
    TABLE.with(|t| *t.borrow_mut() = parse(code));
    CURRENT.with(|c| *c.borrow_mut() = code.to_string());
}

/// Code of the active locale ("tr", "en", ...).
pub fn current() -> String {
    CURRENT.with(|c| c.borrow().clone())
}

/// Upper case for the engraved caps labels; Turkish and Azerbaijani keep the dot of i (i -> İ,
/// ı -> I), which `str::to_uppercase` does not know about.
pub fn upper(s: &str) -> String {
    let dotted = matches!(current().as_str(), "tr" | "az");
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'i' if dotted => out.push('İ'),
            'ı' if dotted => out.push('I'),
            _ => out.extend(ch.to_uppercase()),
        }
    }
    out
}

/// True when the active language writes decimals with a comma ("0,5" in Turkish, German,
/// French...), false for a point (English, Japanese, Korean, Chinese).
pub fn decimal_comma() -> bool {
    !matches!(current().as_str(), "en" | "en-GB" | "ja" | "ko" | "zh" | "zh-Hant")
}

/// Translated string for `key`, English if the locale lacks it, the key itself if nobody has it.
pub fn t(key: &str) -> String {
    if let Some(s) = TABLE.with(|t| t.borrow().get(key).cloned()) {
        return s;
    }
    if let Some(s) = FALLBACK.with(|f| f.borrow().get(key).cloned()) {
        return s;
    }
    key.to_string()
}

/// A percentage in the UI language: "74%", in Turkish "%74". `n` is the number already formatted.
pub fn percent(n: &str) -> String {
    // "74%" when no locale is loaded (tests, a broken file)
    let pattern = t("units.percent");
    if pattern.contains("{n}") { pattern.replace("{n}", n) } else { format!("{n}%") }
}

/// `t(key)` with `{name}` placeholders replaced.
pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    let mut s = t(key);
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every embedded locale parses. English and Turkish carry every key; the other locales
    /// (inherited from winstats) may lag behind for new strings, which fall back to English,
    /// but carry no key English lacks and keep the same placeholders.
    #[test]
    fn locales_are_complete() {
        let en = parse("en");
        assert!(!en.is_empty());
        for (code, _, text) in LOCALES {
            text.parse::<toml::Table>().unwrap_or_else(|e| panic!("{code}: {e}"));
            let table = parse(code);
            let full = matches!(*code, "en" | "tr");
            for (key, value) in &en {
                let Some(other) = table.get(key) else {
                    assert!(!full, "{code}: missing {key}");
                    continue;
                };
                for ph in value.split('{').skip(1).filter_map(|s| s.split('}').next()) {
                    assert!(other.contains(&format!("{{{ph}}}")), "{code}: {key} lacks {{{ph}}}");
                }
            }
            for key in table.keys() {
                assert!(en.contains_key(key), "{code}: extra key {key}");
            }
        }
    }
}
