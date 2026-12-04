//! Translations. One JSON file per language in `i18n/`, embedded at
//! compile time and shared by the tray menu and the dashboard.

use std::collections::BTreeMap;

/// Supported languages: code and JSON source.
pub const LANGS: &[(&str, &str)] = &[
    ("en", include_str!("../i18n/en.json")),
    ("pt", include_str!("../i18n/pt.json")),
    ("es", include_str!("../i18n/es.json")),
    ("ja", include_str!("../i18n/ja.json")),
];

/// Strings of one language with English fallback.
#[derive(Debug, Clone)]
pub struct Strings {
    code: &'static str,
    map: BTreeMap<String, String>,
    fallback: BTreeMap<String, String>,
}

fn parse(src: &str) -> BTreeMap<String, String> {
    serde_json::from_str(src).expect("translation files are valid JSON objects of strings")
}

/// Normalizes a code or OS locale (`pt-BR`, `ja_JP.UTF-8`) to a supported
/// language, or `None`.
pub fn normalize(locale: &str) -> Option<&'static str> {
    let lower = locale.to_ascii_lowercase();
    let base = lower.split(['-', '_', '.']).next().unwrap_or("");
    LANGS.iter().map(|(c, _)| *c).find(|c| *c == base)
}

/// Language of the operating system, or English.
pub fn system_language() -> &'static str {
    sys_locale::get_locale()
        .as_deref()
        .and_then(normalize)
        .unwrap_or("en")
}

impl Strings {
    /// Loads a language (unknown codes give English).
    pub fn load(code: &str) -> Strings {
        let (code, src) = LANGS
            .iter()
            .find(|(c, _)| *c == code)
            .copied()
            .unwrap_or(LANGS[0]);
        Strings {
            code,
            map: parse(src),
            fallback: parse(LANGS[0].1),
        }
    }

    /// Language code.
    pub fn code(&self) -> &'static str {
        self.code
    }

    /// Looks a key up; missing keys show the key itself so they are
    /// noticed in review.
    pub fn t(&self, key: &str) -> String {
        self.map
            .get(key)
            .or_else(|| self.fallback.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    /// Looks a key up and fills `{name}` placeholders.
    pub fn f(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut s = self.t(key);
        for (k, v) in args {
            s = s.replace(&format!("{{{k}}}"), v);
        }
        s
    }

    /// All strings as JSON for the dashboard.
    pub fn to_json(&self) -> serde_json::Value {
        let mut all = self.fallback.clone();
        all.extend(self.map.clone());
        serde_json::to_value(all).expect("map of strings")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn placeholders(s: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = s;
        while let Some(i) = rest.find('{') {
            let Some(j) = rest[i..].find('}') else { break };
            out.insert(rest[i + 1..i + j].to_string());
            rest = &rest[i + j + 1..];
        }
        out
    }

    #[test]
    fn every_language_has_every_key_and_placeholder() {
        let en = parse(LANGS[0].1);
        for (code, src) in LANGS {
            let m = parse(src);
            let missing: Vec<_> = en.keys().filter(|k| !m.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{code} misses {missing:?}");
            let extra: Vec<_> = m.keys().filter(|k| !en.contains_key(*k)).collect();
            assert!(extra.is_empty(), "{code} has unknown keys {extra:?}");
            for (k, v) in &m {
                assert_eq!(placeholders(v), placeholders(&en[k]), "{code} {k}");
                assert!(!v.trim().is_empty(), "{code} {k} is empty");
            }
        }
    }

    #[test]
    fn no_dashes_emoji_or_smart_quotes() {
        for (code, src) in LANGS {
            for (k, v) in parse(src) {
                for c in v.chars() {
                    let bad = matches!(c, '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{2018}'..='\u{201F}' | '\u{FF5E}' | '\u{301C}')
                        || (c as u32) >= 0x1F000
                        || ('\u{2600}'..='\u{27BF}').contains(&c);
                    assert!(!bad, "{code} {k} contains {c:?}");
                }
                if *code == "en" {
                    assert!(v.is_ascii(), "en {k} must be plain ASCII");
                }
            }
        }
    }

    #[test]
    fn locale_normalization_and_formatting() {
        assert_eq!(normalize("pt-BR"), Some("pt"));
        assert_eq!(normalize("ja_JP.UTF-8"), Some("ja"));
        assert_eq!(normalize("ES"), Some("es"));
        assert_eq!(normalize("de-DE"), None);
        let s = Strings::load("pt");
        assert_eq!(s.f("state.game", &[("game", "Arena")]), "Protegendo Arena");
        assert_eq!(Strings::load("xx").code(), "en");
        assert_eq!(s.t("no.such.key"), "no.such.key");
    }
}
