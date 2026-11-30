//! Fluent strings from `design/i18n/{en,vi}/main.ftl`, compiled in. Every visible string comes
//! from here; there is no hard-coded text (FR-SET-02, NFR-I18N-01).

use fluent_bundle::concurrent::FluentBundle;
pub use fluent_bundle::FluentArgs;
use fluent_bundle::FluentResource;
use unic_langid::LanguageIdentifier;

const EN: &str = include_str!("../../../design/i18n/en/main.ftl");
const VI: &str = include_str!("../../../design/i18n/vi/main.ftl");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    Vi,
}

impl Locale {
    /// `vi`, `vi_VN.UTF-8`, `en-US` … anything else falls back to English.
    pub fn from_tag(tag: &str) -> Locale {
        if tag.to_ascii_lowercase().starts_with("vi") {
            Locale::Vi
        } else {
            Locale::En
        }
    }

    pub fn from_env() -> Locale {
        for v in ["WISEMANN_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(v) {
                if !val.is_empty() {
                    return Locale::from_tag(&val);
                }
            }
        }
        Locale::En
    }

    fn source(self) -> &'static str {
        match self {
            Locale::En => EN,
            Locale::Vi => VI,
        }
    }

    fn langid(self) -> LanguageIdentifier {
        match self {
            Locale::En => "en".parse().expect("static"),
            Locale::Vi => "vi".parse().expect("static"),
        }
    }
}

pub struct Strings {
    bundle: FluentBundle<FluentResource>,
}

impl Strings {
    pub fn new(locale: Locale) -> Strings {
        let res = FluentResource::try_new(locale.source().to_owned()).expect("valid Fluent");
        let mut bundle = FluentBundle::new_concurrent(vec![locale.langid()]);
        bundle.set_use_isolating(false);
        bundle.add_resource(res).expect("no duplicate keys");
        Strings { bundle }
    }

    /// The message, or the key itself when missing (tests catch missing keys).
    pub fn get(&self, key: &str) -> String {
        self.get_args(key, None)
    }

    pub fn get_args(&self, key: &str, args: Option<&FluentArgs>) -> String {
        let Some(msg) = self.bundle.get_message(key) else {
            return key.to_owned();
        };
        let Some(pattern) = msg.value() else {
            return key.to_owned();
        };
        let mut errs = vec![];
        self.bundle
            .format_pattern(pattern, args, &mut errs)
            .into_owned()
    }

    pub fn has(&self, key: &str) -> bool {
        self.bundle.has_message(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(src: &str) -> Vec<String> {
        src.lines()
            .filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_lowercase()))
            .filter_map(|l| l.split('=').next())
            .map(|k| k.trim().to_owned())
            .collect()
    }

    #[test]
    fn en_and_vi_have_the_same_keys() {
        let (mut en, mut vi) = (keys(EN), keys(VI));
        en.sort();
        vi.sort();
        assert_eq!(en, vi, "Fluent key parity (NFR-I18N-01)");
    }

    #[test]
    fn vietnamese_resolves() {
        assert_eq!(Strings::new(Locale::En).get("app-name"), "WiseMann");
        assert!(Strings::new(Locale::Vi).has("app-tagline"));
    }
}
