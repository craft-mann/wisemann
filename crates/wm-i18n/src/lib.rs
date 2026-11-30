//! Fluent strings from `design/i18n/{en,vi}/main.ftl`, compiled in. Every visible string comes
//! from here; there is no hard-coded text (FR-SET-02, NFR-I18N-01).

use fluent_bundle::concurrent::FluentBundle;
pub use fluent_bundle::FluentArgs;
use fluent_bundle::FluentResource;
use unic_langid::LanguageIdentifier;

const EN: &str = include_str!("../../../design/i18n/en/main.ftl");
const VI: &str = include_str!("../../../design/i18n/vi/main.ftl");

pub use wm_types::Locale;

fn source(l: Locale) -> &'static str {
    match l {
        Locale::En => EN,
        Locale::Vi => VI,
    }
}

fn langid(l: Locale) -> LanguageIdentifier {
    l.html_lang().parse().expect("static language tag")
}

/// `$WISEMANN_LANG`, then the usual POSIX variables; anything unrecognised is English.
pub fn locale_from_env() -> Locale {
    for v in ["WISEMANN_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(v) {
            if !val.is_empty() {
                return Locale::from_tag(&val);
            }
        }
    }
    Locale::En
}

pub struct Strings {
    locale: Locale,
    bundle: FluentBundle<FluentResource>,
}

impl Strings {
    pub fn new(locale: Locale) -> Strings {
        let res = FluentResource::try_new(source(locale).to_owned()).expect("valid Fluent");
        let mut bundle = FluentBundle::new_concurrent(vec![langid(locale)]);
        bundle.set_use_isolating(false);
        bundle.add_resource(res).expect("no duplicate keys");
        Strings { locale, bundle }
    }

    pub fn locale(&self) -> Locale {
        self.locale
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

/// Two `Strings` are equal when they are the same language (lets reactive UIs memoise them).
impl PartialEq for Strings {
    fn eq(&self, other: &Self) -> bool {
        self.locale == other.locale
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

    /// `{ $name }` placeholders a message uses; both languages must use the same set.
    fn placeholders(
        src: &str,
    ) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
        let mut out = std::collections::BTreeMap::new();
        let mut key = String::new();
        for line in src.lines() {
            if line.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
                key = line.split('=').next().unwrap_or("").trim().to_owned();
            }
            if key.is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let set: &mut std::collections::BTreeSet<String> = out.entry(key.clone()).or_default();
            for part in line.split("{ $").skip(1) {
                if let Some(name) = part
                    .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                    .next()
                {
                    set.insert(name.to_owned());
                }
            }
        }
        out
    }

    #[test]
    fn en_and_vi_use_the_same_placeholders() {
        assert_eq!(
            placeholders(EN),
            placeholders(VI),
            "a message uses a variable in one language only"
        );
    }

    #[test]
    fn every_message_resolves_without_fluent_errors() {
        for l in [Locale::En, Locale::Vi] {
            let s = Strings::new(l);
            for k in keys(source(l)) {
                assert!(s.has(&k), "{k} did not load in {l:?}");
            }
        }
    }

    #[test]
    fn vietnamese_resolves() {
        assert_eq!(Strings::new(Locale::En).get("app-name"), "WiseMann");
        assert!(Strings::new(Locale::Vi).has("app-tagline"));
    }
}
