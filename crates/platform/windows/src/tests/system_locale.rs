/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.376690
+ Revised: 	2026/12/20 00:11:07.832824
*/

//! The system's display language (`adapters/system_locale.py`): Windows' UI language first, then the process
//! locale, then the usual environment variables, `""` (logged) when nothing tells.

use crate::system_locale::{LocaleSource, System, ctype_locale, system_locale_tag};
use bounty_board_core::log_capture::logs_at;
use std::collections::HashMap;
use tracing::Level;

#[derive(Default)]
struct Source {
    lcid: Option<u16>,
    names: HashMap<u16, String>,
    process: Option<String>,
    env: HashMap<&'static str, String>,
}

impl LocaleSource for Source {
    fn ui_language(&self) -> Option<u16> {
        self.lcid
    }

    fn locale_name(&self, lcid: u16) -> Option<String> {
        self.names.get(&lcid).cloned()
    }

    fn process_locale(&self) -> Option<String> {
        self.process.clone()
    }

    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }
}

#[test]
fn unit_windows_ui_language_comes_first_as_an_underscored_tag() {
    let source = Source {
        lcid: Some(0x0c0a),
        names: HashMap::from([(0x0c0a, "es-ES".to_owned())]),
        process: Some("it_IT".to_owned()),
        env: HashMap::from([("LANG", "fr_FR.UTF-8".to_owned())]),
    };
    assert_eq!(system_locale_tag(&source), "es_ES");
}

#[test]
fn unit_an_unknown_windows_language_falls_back_to_the_environment() {
    let source = Source {
        lcid: Some(0x7777),
        env: HashMap::from([
            ("LC_ALL", String::new()),
            ("LC_MESSAGES", "pt_BR".to_owned()),
            ("LANG", "fr".to_owned()),
        ]),
        ..Source::default()
    };
    let (tag, logs) = logs_at(Level::WARN, || system_locale_tag(&source));
    assert_eq!(tag, "pt_BR");
    assert!(
        logs.contains("unknown Windows display language id 0x7777"),
        "{logs}"
    );
}

#[test]
fn unit_the_process_locale_comes_before_the_environment() {
    let source = Source {
        lcid: Some(0x7777),
        process: Some("it-IT".to_owned()),
        env: HashMap::from([("LC_ALL", "pt_BR".to_owned())]),
        ..Source::default()
    };
    assert_eq!(system_locale_tag(&source), "it_IT");
    let empty = Source {
        process: Some(String::new()),
        env: HashMap::from([("LANG", "fr".to_owned())]),
        ..Source::default()
    };
    assert_eq!(system_locale_tag(&empty), "fr");
}

#[test]
fn unit_the_ctype_locale_drops_its_encoding_and_names_no_language_for_c() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    };
    assert_eq!(
        ctype_locale(env(&[("LANG", "it_IT.UTF-8")])).as_deref(),
        Some("it_IT")
    );
    assert_eq!(
        ctype_locale(env(&[("LC_CTYPE", "de_DE@euro"), ("LANG", "fr")])).as_deref(),
        Some("de_DE")
    );
    assert_eq!(
        ctype_locale(env(&[("LC_ALL", ""), ("LANG", "es_ES")])).as_deref(),
        Some("es_ES")
    );
    assert_eq!(ctype_locale(env(&[("LC_ALL", "C.UTF-8")])), None);
    assert_eq!(ctype_locale(env(&[("LANG", "POSIX")])), None);
    assert_eq!(ctype_locale(env(&[("LANG", ".UTF-8")])), None);
    assert_eq!(ctype_locale(env(&[])), None);
}

#[test]
fn unit_nothing_to_tell_by_is_empty_and_logged() {
    let (tag, logs) = logs_at(Level::WARN, || system_locale_tag(&Source::default()));
    assert_eq!(tag, "");
    assert!(logs.contains("system language unknown"), "{logs}");
}

#[cfg(windows)]
#[test]
fn unit_the_real_system_names_its_language() {
    let system = System;
    let lcid = system.ui_language().unwrap();
    let name = system.locale_name(lcid).unwrap();
    assert!(name.len() >= 2 && !name.contains('\0'), "{name:?}");
    assert_eq!(system.locale_name(0x7777), None);
    assert_eq!(system_locale_tag(&system), name.replace('-', "_"));
    let process = system.process_locale().unwrap();
    assert!(process.len() >= 2 && !process.contains('\0'), "{process:?}");
    assert_eq!(system.env("PATH"), std::env::var("PATH").ok());
}

#[test]
fn test_system_locale_from_the_process_locale_off_windows() {
    let source = Source {
        process: Some("it_IT".to_owned()),
        ..Source::default()
    };
    assert_eq!(system_locale_tag(&source), "it_IT");
}

#[test]
fn test_system_locale_from_the_environment_last() {
    let source = Source {
        env: HashMap::from([("LANG", "fr_FR.UTF-8".to_owned())]),
        ..Source::default()
    };
    assert_eq!(system_locale_tag(&source), "fr_FR.UTF-8");
}

#[test]
fn test_unknown_system_locale_is_logged() {
    let (tag, logs) = logs_at(Level::WARN, || system_locale_tag(&Source::default()));
    assert_eq!(tag, "");
    assert!(logs.contains("system language unknown"), "{logs}");
}

#[test]
fn test_system_locale_from_the_windows_display_language() {
    let source = Source {
        lcid: Some(0x0c0a),
        names: HashMap::from([(0x0c0a, "es-ES".to_owned())]),
        ..Source::default()
    };
    assert_eq!(system_locale_tag(&source), "es_ES");
}

#[test]
fn test_an_unknown_windows_language_id_is_logged_and_falls_back() {
    let source = Source {
        lcid: Some(0xffff),
        ..Source::default()
    };
    let (tag, logs) = logs_at(Level::WARN, || system_locale_tag(&source));
    assert_eq!(tag, "");
    assert!(
        logs.contains("unknown Windows display language id 0xffff"),
        "{logs}"
    );
}

#[cfg(windows)]
#[test]
fn test_windows_display_language_is_a_known_tag() {
    let language = bounty_board_i18n::resolve(Some(&system_locale_tag(&System)));
    assert!(
        bounty_board_i18n::LANGUAGES
            .iter()
            .any(|(code, _)| *code == language),
        "{language}"
    );
}
