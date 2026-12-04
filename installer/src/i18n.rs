//! User interface strings, one JSON file per language in `i18n/`.

use std::collections::BTreeMap;

/// A supported language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English.
    En,
    /// Portuguese (Brazil).
    Pt,
    /// Spanish.
    Es,
    /// Japanese.
    Ja,
}

impl Lang {
    /// Every language in picker order.
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Pt, Lang::Es, Lang::Ja];

    /// ISO 639-1 code.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt",
            Lang::Es => "es",
            Lang::Ja => "ja",
        }
    }

    /// Name of the language in itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Pt => "Português",
            Lang::Es => "Español",
            Lang::Ja => "日本語",
        }
    }

    /// Parses a code such as `pt`, `pt-BR` or `ja_JP.UTF-8`.
    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.get(..2)?.to_ascii_lowercase();
        Lang::ALL.into_iter().find(|l| l.code() == c)
    }

    fn source(self) -> &'static str {
        match self {
            Lang::En => include_str!("../i18n/en.json"),
            Lang::Pt => include_str!("../i18n/pt.json"),
            Lang::Es => include_str!("../i18n/es.json"),
            Lang::Ja => include_str!("../i18n/ja.json"),
        }
    }
}

/// Parsed strings of one language with English fallback.
pub struct Strings {
    /// Active language.
    pub lang: Lang,
    map: BTreeMap<String, String>,
    en: BTreeMap<String, String>,
}

fn parse(lang: Lang) -> BTreeMap<String, String> {
    serde_json::from_str(lang.source()).unwrap_or_default()
}

impl Strings {
    /// Loads a language.
    pub fn new(lang: Lang) -> Strings {
        Strings {
            lang,
            map: parse(lang),
            en: parse(Lang::En),
        }
    }

    /// Looks up a key (English, then the key itself, as fallback).
    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.map
            .get(key)
            .or_else(|| self.en.get(key))
            .map(String::as_str)
            .unwrap_or(key)
    }

    /// Looks up a key and fills `{name}` placeholders.
    pub fn f(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut s = self.t(key).to_string();
        for (k, v) in args {
            s = s.replace(&format!("{{{k}}}"), v);
        }
        s
    }
}

/// Guesses the user's language from the environment (LANG, LC_ALL) or
/// the Windows user locale.
pub fn detect() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Some(l) = std::env::var(var).ok().as_deref().and_then(Lang::from_code) {
            return l;
        }
    }
    crate::platform::user_locale()
        .as_deref()
        .and_then(Lang::from_code)
        .unwrap_or(Lang::En)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_the_same_keys_and_placeholders() {
        let en = parse(Lang::En);
        assert!(en.len() > 40);
        let ph = |s: &str| {
            let mut v: Vec<String> = s
                .split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}').map(|x| x.0.to_string()))
                .collect();
            v.sort();
            v
        };
        for lang in Lang::ALL {
            let m = parse(lang);
            let a: Vec<&String> = en.keys().collect();
            let b: Vec<&String> = m.keys().collect();
            assert_eq!(a, b, "keys of {}", lang.code());
            for (k, v) in &m {
                assert!(!v.trim().is_empty(), "{}:{k} is empty", lang.code());
                assert_eq!(ph(v), ph(&en[k]), "{}:{k} placeholders", lang.code());
            }
        }
    }

    #[test]
    fn codes_parse() {
        assert_eq!(Lang::from_code("pt_BR.UTF-8"), Some(Lang::Pt));
        assert_eq!(Lang::from_code("JA"), Some(Lang::Ja));
        assert_eq!(Lang::from_code("de"), None);
        assert_eq!(Strings::new(Lang::Es).t("nav.next"), "Siguiente");
        assert_eq!(
            Strings::new(Lang::En).f("progress.file", &[("n", "2"), ("total", "5")]),
            "File 2 of 5"
        );
    }
}
