/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:52:55.404213
+ Revised: 	2026/12/23 15:00:14.681205
*/

//! A filter over a changing set of options: "All" plus one toggle per option, drawn as chips or as a checklist.
//!
//! The pick is either every option, the ones that appear later (a new region) included, or an explicit set.
//! Picking every option one by one goes back to every option.

use bounty_board_i18n::Translator;
use std::collections::BTreeSet;

/// One toggle of the filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle<'a> {
    /// The one that picks every option (shown as "All").
    All,
    Option(&'a str),
}

/// The key of [`Toggle::All`]; no option is called so.
const ALL: &str = "*";

impl<'a> Toggle<'a> {
    /// The toggle a control calls `key`.
    pub fn of(key: &'a str) -> Self {
        if key == ALL {
            Self::All
        } else {
            Self::Option(key)
        }
    }

    /// What a control calls it: the option itself, or `*`.
    pub fn key(self) -> &'a str {
        match self {
            Self::All => ALL,
            Self::Option(option) => option,
        }
    }
}

/// How a toggle is drawn: "All" is partly ticked while some options are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ticked {
    Yes,
    Partly,
    No,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptionFilter {
    options: Vec<String>,
    /// `None`: every option.
    picked: Option<BTreeSet<String>>,
}

impl OptionFilter {
    /// The filter as `saved`; its options come with [`Self::set_options`].
    pub fn new(saved: Option<&[String]>) -> Self {
        Self {
            options: Vec::new(),
            picked: saved.map(|saved| saved.iter().cloned().collect()),
        }
    }

    pub fn set_options(&mut self, options: Vec<String>) {
        self.options = options;
    }

    pub fn options(&self) -> &[String] {
        &self.options
    }

    /// What to remember: `None` for every option, otherwise the picked ones, those gone for now included.
    pub fn saved(&self) -> Option<Vec<String>> {
        let picked = self.picked.as_ref()?;
        Some(picked.iter().cloned().collect())
    }

    /// Whether the filter lets `option` through.
    pub fn shows(&self, option: &str) -> bool {
        self.selected().contains(&option)
    }

    /// The options let through, in their order.
    pub fn selected(&self) -> Vec<&str> {
        let all = self.options.iter().map(String::as_str);
        match &self.picked {
            None => all.collect(),
            Some(picked) => all.filter(|option| picked.contains(*option)).collect(),
        }
    }

    pub fn shows_everything(&self) -> bool {
        self.picked.is_none() || self.selected().len() == self.options.len()
    }

    pub fn toggle(&mut self, toggle: Toggle<'_>) {
        if self.options.is_empty() && self.picked.is_none() {
            return; // nothing on offer yet: "none of them" would hide what comes
        }
        self.picked = match (toggle, self.picked.take()) {
            (Toggle::All, None) => Some(BTreeSet::new()),
            (Toggle::All, Some(_)) => None,
            (Toggle::Option(option), picked) => self.flipped(option, picked),
        };
    }

    fn flipped(&self, option: &str, picked: Option<BTreeSet<String>>) -> Option<BTreeSet<String>> {
        let mut picked = picked.unwrap_or_else(|| self.options.iter().cloned().collect());
        if !picked.remove(option) {
            picked.insert(option.to_owned());
        }
        let every = self.options.iter().all(|option| picked.contains(option));
        (!every).then_some(picked)
    }

    /// Whether a chip is drawn picked. "All" only while new options would show too.
    pub fn is_on(&self, toggle: Toggle<'_>) -> bool {
        match (&self.picked, toggle) {
            (None, _) => true,
            (Some(_), Toggle::All) => false,
            (Some(picked), Toggle::Option(option)) => picked.contains(option),
        }
    }

    /// How a checklist's row is ticked.
    pub fn ticked(&self, toggle: Toggle<'_>) -> Ticked {
        match toggle {
            Toggle::Option(_) if self.is_on(toggle) => Ticked::Yes,
            Toggle::All if self.shows_everything() => Ticked::Yes,
            Toggle::All if !self.selected().is_empty() => Ticked::Partly,
            Toggle::Option(_) | Toggle::All => Ticked::No,
        }
    }

    /// What the filter lets through, in a few words: All, None, the one option (as `label` names it), or "2 of 5".
    pub fn summary(&self, translator: &Translator, label: impl Fn(&str) -> String) -> String {
        match self.selected().as_slice() {
            _ if self.shows_everything() => translator.t("filter.all", &[]),
            [] => translator.t("filter.none", &[]),
            [only] => label(only),
            shown => {
                let (shown, total) = (shown.len(), self.options.len());
                translator.t("filter.some", &[("shown", &shown), ("total", &total)])
            }
        }
    }
}
