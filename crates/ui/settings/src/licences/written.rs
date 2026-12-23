/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:17.455379
+ Revised: 	2026/12/22 14:28:50.808313
*/

//! The libraries and their licences, as `scripts/rust_credits.py` wrote them down.

use serde::Deserialize;
use std::{fmt, sync::LazyLock};

const FILE: &str = include_str!("../../assets/credits.json");

/// Whose work the app is built with.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Works {
    /// The icon font's licence, in `texts`.
    font: usize,
    pub libraries: Vec<Library>,
    /// Every licence text once.
    texts: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Library {
    pub name: String,
    pub version: String,
    licences: Vec<Licence>,
}

#[derive(Debug, Deserialize)]
struct Licence {
    name: String,
    text: usize,
}

impl fmt::Display for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.name, self.version)
    }
}

impl Library {
    /// Its licences by name, each once.
    pub fn licence_names(&self) -> String {
        let mut names: Vec<&str> = self.licences.iter().map(|one| one.name.as_str()).collect();
        names.dedup();
        names.join(" · ")
    }
}

impl Works {
    fn text(&self, at: usize) -> &str {
        self.texts.get(at).map_or("", String::as_str)
    }

    pub fn font(&self) -> &str {
        self.text(self.font)
    }

    /// A library's licences to read, one after the other.
    pub fn licences_of(&self, library: &Library) -> String {
        let texts = library.licences.iter().map(|one| self.text(one.text));
        texts.collect::<Vec<_>>().join("\n\n\n")
    }
}

/// Read the first time the Settings tab is made. The file is part of the program and a test reads it, so it can't be
/// wrong in a build that passed them; if it were, the fold would list no library and the log would say why.
pub(crate) fn works() -> &'static Works {
    static WORKS: LazyLock<Works> = LazyLock::new(|| {
        serde_json::from_str(FILE).unwrap_or_else(|error| {
            tracing::error!(target: "bounty_board::window", "the third-party licences can't be read: {error}");
            Works::default()
        })
    });
    &WORKS
}
