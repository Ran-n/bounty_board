/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.328677
+ Revised: 	2026/12/15 10:34:29.496883
*/

//! A set of catalogs with the language in use: the lookups, the fallbacks and the logging of what is missing.

use crate::{
    DEFAULT, LANGUAGES, SYSTEM, Value,
    catalog::{self, BUNDLED, Catalog},
    dates::{self, Moment, Names, NeedsTimeOfDay},
    fill,
};
use std::sync::{OnceLock, RwLock};

const TARGET: &str = "bounty_board::i18n";

/// Catalogs (each read once, when first used) and the language they are read in.
pub struct Translator {
    sources: Vec<(&'static str, String)>,
    catalogs: Vec<OnceLock<Catalog>>,
    current: RwLock<&'static str>,
    system: RwLock<&'static str>,
}

/// The supported language a locale tag ("es_ES", "gl-ES", "ja") names; English when it isn't supported.
pub fn resolve(tag: Option<&str>) -> &'static str {
    let tag = tag.unwrap_or_default().replace('-', "_");
    let code = tag.split('_').next().unwrap_or_default();
    let code = code.split('.').next().unwrap_or_default().to_lowercase();
    supported(&code).unwrap_or(DEFAULT)
}

fn supported(code: &str) -> Option<&'static str> {
    LANGUAGES
        .iter()
        .map(|(known, _)| *known)
        .find(|known| *known == code)
}

impl Translator {
    /// The catalogs the app ships.
    pub fn bundled() -> Self {
        Self::from_sources(
            BUNDLED
                .iter()
                .map(|(code, json)| (*code, (*json).to_owned())),
        )
    }

    /// Catalogs from the JSON given for each language code; a supported language without one has none.
    pub fn from_sources(sources: impl IntoIterator<Item = (&'static str, String)>) -> Self {
        let sources: Vec<_> = sources.into_iter().collect();
        let catalogs = sources.iter().map(|_| OnceLock::new()).collect();
        Self {
            sources,
            catalogs,
            current: RwLock::new(DEFAULT),
            system: RwLock::new(DEFAULT),
        }
    }

    /// Every key of one language's catalog with its text (for checks and tests).
    pub fn keys(&self, code: &str) -> &Catalog {
        static EMPTY: Catalog = Catalog::new();
        let Some(index) = self.sources.iter().position(|(known, _)| *known == code) else {
            tracing::error!(target: TARGET, code, "no translation catalog");
            return &EMPTY;
        };
        self.catalogs[index].get_or_init(|| catalog::parse(code, &self.sources[index].1))
    }

    pub fn configure(&self, system_tag: Option<&str>) -> &'static str {
        let code = resolve(system_tag);
        *write(&self.system) = code;
        tracing::info!(target: TARGET, code, tag = ?system_tag, "system language");
        code
    }

    pub fn system_language(&self) -> &'static str {
        read(&self.system)
    }

    pub fn choose(&self, setting: &str) -> &'static str {
        let code = if setting == SYSTEM {
            self.system_language()
        } else {
            resolve(Some(setting))
        };
        let mut current = write(&self.current);
        if *current != code {
            tracing::info!(target: TARGET, code, "language");
        }
        *current = code;
        code
    }

    pub fn language(&self) -> &'static str {
        read(&self.current)
    }

    pub fn t(&self, key: &str, values: &[Value<'_>]) -> String {
        self.fill(key, &self.lookup(key), values)
    }

    pub fn tn(&self, key: &str, count: i64, values: &[Value<'_>]) -> String {
        let language = self.language();
        let form = format!("{key}.{}", plural_form(language, count));
        let found = [language, DEFAULT].into_iter().find_map(|code| {
            self.keys(code)
                .get(&form)
                .filter(|text| !text.is_empty())
                .cloned()
        });
        let text = found.unwrap_or_else(|| self.lookup(&format!("{key}.other")));
        let mut all: Vec<Value<'_>> = vec![("count", &count)];
        all.extend_from_slice(values);
        self.fill(key, &text, &all)
    }

    pub fn label(&self, group: &str, name: &str) -> String {
        let key = format!("{group}.{name}");
        if self.keys(DEFAULT).contains_key(&key) {
            self.t(&key, &[])
        } else {
            name.to_owned()
        }
    }

    pub fn format_date(&self, moment: Moment, style: &str) -> Result<String, NeedsTimeOfDay> {
        let pattern = self.t(&format!("date.{style}"), &[]);
        let (weekdays, weekdays_short) = (
            self.t("date.weekdays", &[]),
            self.t("date.weekdays_short", &[]),
        );
        let (months, months_short) = (self.t("date.months", &[]), self.t("date.months_short", &[]));
        let names = Names {
            weekdays: weekdays.split(',').collect(),
            weekdays_short: weekdays_short.split(',').collect(),
            months: months.split(',').collect(),
            months_short: months_short.split(',').collect(),
        };
        dates::format(&pattern, moment, &names, style)
    }

    pub fn decimal(&self, value: f64, digits: usize) -> String {
        format!("{value:.digits$}").replace('.', &self.t("number.decimal_separator", &[]))
    }

    fn lookup(&self, key: &str) -> String {
        if let Some(text) = self.keys(self.language()).get(key) {
            return text.clone();
        }
        if let Some(text) = self.keys(DEFAULT).get(key) {
            return text.clone();
        }
        tracing::error!(target: TARGET, key, "missing translation key");
        key.to_owned()
    }

    fn fill(&self, key: &str, text: &str, values: &[Value<'_>]) -> String {
        if values.is_empty() {
            return text.to_owned();
        }
        fill::fill(text, values).unwrap_or_else(|error| {
            let names: Vec<_> = values.iter().map(|(name, _)| *name).collect();
            tracing::error!(target: TARGET, key, language = self.language(), ?names, %error, "translation can't be filled");
            text.to_owned()
        })
    }
}

/// Which plural form a count takes in a language: Japanese has one form, French counts 0 as singular.
pub(crate) fn plural_form(code: &str, count: i64) -> &'static str {
    let singular = match code {
        "ja" => false,
        "fr" => count == 0 || count == 1,
        _ => count == 1,
    };
    if singular { "one" } else { "other" }
}

fn read(lock: &RwLock<&'static str>) -> &'static str {
    *lock
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write<'a>(lock: &'a RwLock<&'static str>) -> std::sync::RwLockWriteGuard<'a, &'static str> {
    lock.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
