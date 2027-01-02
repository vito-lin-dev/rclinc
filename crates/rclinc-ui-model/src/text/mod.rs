//! All text of the interface, in two tables with the same names.

mod en;
mod names;
mod phone;
mod zh_hant;

use serde::{Deserialize, Serialize};

pub use names::{Text, Trouble};

/// A language of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    /// English, which is also for everybody whose language is missing.
    #[default]
    #[serde(rename = "en")]
    English,
    /// Traditional Chinese.
    #[serde(rename = "zh-TW")]
    Chinese,
}

impl Language {
    /// Chooses one for a system set to `locale`, such as `zh-Hant-TW`, `zh_HK.UTF-8` or
    /// `de-DE`.
    pub fn of_system(locale: &str) -> Self {
        let locale = locale.to_lowercase();
        let mut parts = locale.split(['-', '_', '.', '@']);
        let is_chinese = parts.next() == Some("zh");
        let parts: Vec<_> = parts.collect();
        let has = |part| parts.contains(&part);
        // The script counts more than the region.
        let is_traditional = !has("hans") && ["hant", "tw", "hk", "mo"].into_iter().any(has);
        if is_chinese && is_traditional {
            Self::Chinese
        } else {
            Self::English
        }
    }

    /// The name in `config.toml`.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Chinese => "zh-TW",
        }
    }

    pub(crate) fn from_code(code: &str) -> Option<Self> {
        let languages = [Self::English, Self::Chinese];
        languages
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// A text without variable parts.
    pub fn text(self, text: Text) -> &'static str {
        match self {
            Self::English => en::text(text),
            Self::Chinese => zh_hant::text(text),
        }
    }

    /// Puts `values` where the text has their names in braces.
    pub fn fill(self, text: Text, values: &[(&str, &str)]) -> String {
        fill(self.text(text), values)
    }

    /// What happened, why, and what to do about it.
    pub fn trouble(self, trouble: Trouble) -> [&'static str; 3] {
        match self {
            Self::English => en::trouble(trouble),
            Self::Chinese => zh_hant::trouble(trouble),
        }
    }
}

/// A language, and the kind of device that the texts are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Words {
    pub(crate) language: Language,
    pub(crate) on_phone: bool,
}

impl Words {
    fn choose<T>(self, [english, chinese]: [T; 2]) -> T {
        match self.language {
            Language::English => english,
            Language::Chinese => chinese,
        }
    }

    /// See [`Language::text`].
    pub(crate) fn text(self, text: Text) -> &'static str {
        let own = phone::text(text).filter(|_| self.on_phone);
        own.map_or_else(|| self.language.text(text), |texts| self.choose(texts))
    }

    /// See [`Language::fill`].
    pub(crate) fn fill(self, text: Text, values: &[(&str, &str)]) -> String {
        fill(self.text(text), values)
    }

    /// See [`Language::trouble`].
    pub(crate) fn trouble(self, trouble: Trouble) -> [&'static str; 3] {
        let own = phone::trouble(trouble).filter(|_| self.on_phone);
        own.map_or_else(
            || self.language.trouble(trouble),
            |texts| self.choose(texts),
        )
    }
}

fn fill(mut rest: &str, values: &[(&str, &str)]) -> String {
    let mut result = String::new();
    // In one go, so that a value with braces is never filled itself.
    while let Some((before, name, after)) = placeholder(rest) {
        result.push_str(before);
        let value = values.iter().find(|(known, _)| *known == name);
        result.push_str(value.map_or("", |(_, value)| value));
        rest = after;
    }
    result + rest
}

/// Finds the first `{name}` and returns it with what is before and after it.
fn placeholder(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once('{')?;
    let (name, after) = rest.split_once('}')?;
    Some((before, name, after))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const BOTH: [Language; 2] = [Language::English, Language::Chinese];

    fn placeholders(mut text: &str) -> BTreeSet<&str> {
        let mut names = BTreeSet::new();
        while let Some((_, name, after)) = placeholder(text) {
            names.insert(name);
            text = after;
        }
        names
    }

    /// Every text of one language with its name.
    fn all(language: Language) -> Vec<(String, &'static str)> {
        let texts = Text::ALL.iter();
        let texts = texts.map(|text| (format!("{text:?}"), language.text(*text)));
        let troubles = Trouble::ALL.iter().flat_map(|trouble| {
            let parts = language.trouble(*trouble).into_iter();
            parts.map(move |part| (format!("{trouble:?}"), part))
        });
        let texts = texts.chain(troubles);
        // Those for phones have to keep to the same rules.
        let phone = Words {
            language,
            on_phone: true,
        };
        let own = Text::ALL
            .iter()
            .filter(|text| phone::text(**text).is_some());
        let own = own.map(|text| (format!("{text:?} on a phone"), phone.text(*text)));
        let troubles = Trouble::ALL.iter();
        let own_troubles = troubles.filter(|trouble| phone::trouble(**trouble).is_some());
        let own_troubles = own_troubles.flat_map(|trouble| {
            let parts = phone.trouble(*trouble).into_iter();
            parts.map(move |part| (format!("{trouble:?} on a phone"), part))
        });
        texts.chain(own).chain(own_troubles).collect()
    }

    /// What is filled in has to be the same as well.
    #[test]
    fn a_phone_has_its_own_words_only_where_they_differ() {
        for language in BOTH {
            let phone = Words {
                language,
                on_phone: true,
            };
            for text in Text::ALL {
                let (own, common) = (phone.text(*text), language.text(*text));
                assert_eq!(placeholders(own), placeholders(common), "{text:?}");
            }
            let computer = Words {
                language,
                on_phone: false,
            };
            assert_eq!(
                computer.text(Text::NameTitle),
                language.text(Text::NameTitle)
            );
            assert_ne!(phone.text(Text::NameTitle), language.text(Text::NameTitle));
            for trouble in Trouble::ALL {
                let [what, why, fix] = phone.trouble(*trouble);
                assert!(!what.ends_with(['.', '。']), "{what}");
                assert!(why.ends_with(['.', '。']), "{why}");
                assert!(fix.ends_with(['.', '。']), "{fix}");
            }
        }
    }

    #[test]
    fn both_languages_have_every_text() {
        let [english, chinese] = BOTH.map(all);
        assert_eq!(english.len(), chinese.len());
        for ((name, english), (other, chinese)) in english.iter().zip(&chinese) {
            assert_eq!(name, other);
            assert!(!english.trim().is_empty(), "{name}");
            assert!(!chinese.trim().is_empty(), "{name}");
            assert_eq!(placeholders(english), placeholders(chinese), "{name}");
        }
    }

    #[test]
    fn chinese_texts_are_chinese() {
        // Names, units and punctuation.
        let same = [
            Text::SizeKilobytes,
            Text::SizeMegabytes,
            Text::EntryDetail,
            Text::LanguageEnglish,
            Text::LanguageChinese,
        ];
        for text in Text::ALL.iter().filter(|text| !same.contains(text)) {
            let chinese = Language::Chinese.text(*text);
            let has_han = chinese
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
            assert!(has_han, "{text:?}: {chinese}");
            assert_ne!(chinese, Language::English.text(*text));
        }
    }

    /// Words of the program that most people do not know, and what may be said instead even
    /// though it contains one of them.
    const FORBIDDEN: [(&str, &[&str]); 26] = [
        ("daemon", &[]),
        ("member", &["remember"]),
        ("peer", &[]),
        ("group", &[]),
        ("revoke", &[]),
        ("direct", &["connected directly", "both directions"]),
        ("relay", &["relay server"]),
        ("history", &[]),
        ("sensitive", &[]),
        ("dropped", &[]),
        ("reset", &[]),
        ("identity", &[]),
        ("mdns", &[]),
        ("dns", &[]),
        ("config", &[]),
        ("sync", &[]),
        ("clock", &[]),
        ("terminal", &[]),
        ("成員", &[]),
        ("群組", &[]),
        ("撤銷", &[]),
        ("直連", &[]),
        ("中繼", &["中繼伺服器"]),
        ("歷史", &[]),
        ("敏感", &[]),
        ("重設", &[]),
    ];

    #[test]
    fn no_text_uses_words_of_the_program() {
        for (name, text) in BOTH.into_iter().flat_map(all) {
            let text = text.to_lowercase();
            for (word, exceptions) in FORBIDDEN {
                let mut rest = text.clone();
                for exception in exceptions {
                    rest = rest.replace(exception, "");
                }
                assert!(!rest.contains(word), "{word} in {name}: {text}");
            }
        }
    }

    #[test]
    fn no_text_shouts() {
        for (name, text) in BOTH.into_iter().flat_map(all) {
            assert!(!text.contains(['!', '！']), "{name}: {text}");
        }
    }

    #[test]
    fn troubles_are_told_in_three_sentences() {
        for language in BOTH {
            for trouble in Trouble::ALL {
                let [what, why, fix] = language.trouble(*trouble);
                assert!(!what.ends_with(['.', '。']), "{what}");
                assert!(why.ends_with(['.', '。']), "{why}");
                assert!(fix.ends_with(['.', '。']), "{fix}");
                assert!(what != why && why != fix);
            }
        }
    }

    #[test]
    fn invariant_s18_no_text_advises_to_open_the_system() {
        let words = [
            "disable",
            "administrator",
            "sudo",
            "系統管理員",
            "關閉防火牆",
            "停用",
        ];
        for (name, text) in BOTH.into_iter().flat_map(all) {
            let text = text.to_lowercase();
            for word in words {
                assert!(!text.contains(word), "{word} in {name}: {text}");
            }
        }
    }

    #[test]
    fn the_language_follows_the_system() {
        for locale in [
            "zh-TW",
            "zh_TW.UTF-8",
            "zh-Hant-TW",
            "zh-HK",
            "zh-Hant-CN",
            "zh_MO",
        ] {
            assert_eq!(Language::of_system(locale), Language::Chinese, "{locale}");
        }
        for locale in [
            "",
            "C",
            "en-US",
            "de_DE.UTF-8",
            "zh-CN",
            "zh-Hans-TW",
            "zh",
            "tw",
        ] {
            assert_eq!(Language::of_system(locale), Language::English, "{locale}");
        }
        assert_eq!(Language::from_code("zh-TW"), Some(Language::Chinese));
        assert_eq!(Language::from_code("fr"), None);
    }

    #[test]
    fn values_are_filled_in_only_once() {
        let filled = Language::English.fill(
            Text::EntryDetail,
            &[("device", "{size} {x"), ("size", "5 bytes")],
        );
        assert_eq!(filled, "{size} {x, 5 bytes");
    }
}
