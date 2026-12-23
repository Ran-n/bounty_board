/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.702338
+ Revised: 	2026/12/21 14:16:45.702338
*/

//! What went wrong reading a source, kept as the failure it was and put into words only when it is shown: the header
//! asks for it at every frame, so a change of language rewords a problem already on screen. Python worded it when
//! the read failed, and kept the words of the language in use then.

use bounty_board_core::failures::{Source, failure_text_in};
use bounty_board_i18n::Translator;
use std::{error::Error, fmt, sync::Arc};

/// A failure, the source it came from, and the sentence it goes in.
#[derive(Clone)]
pub struct Problem {
    /// None for a problem that is only its sentence (a search cut short).
    failure: Option<Arc<dyn Error + Send + Sync>>,
    source: Source,
    /// The key whose `{error}` the failure's words go in (`failure.products`), if any.
    within: Option<&'static str>,
    translator: &'static Translator,
}

impl Problem {
    /// `failure`, read from `source`, worded in the language the app speaks when it is shown.
    pub fn new(failure: impl Error + Send + Sync + 'static, source: Source) -> Self {
        Self {
            failure: Some(Arc::new(failure)),
            source,
            within: None,
            translator: bounty_board_i18n::shared(),
        }
    }

    /// A problem of `source` that the sentence `key` says on its own.
    pub fn said_by(key: &'static str, source: Source) -> Self {
        Self {
            failure: None,
            source,
            within: Some(key),
            translator: bounty_board_i18n::shared(),
        }
    }

    /// The same problem said within the sentence `key` names, as its `{error}`.
    #[must_use]
    pub fn within(self, key: &'static str) -> Self {
        Self {
            within: Some(key),
            ..self
        }
    }

    /// The same problem, worded by `translator`.
    #[must_use]
    pub fn in_words_of(self, translator: &'static Translator) -> Self {
        Self { translator, ..self }
    }

    /// The problem in words, in its translator's language now.
    pub fn worded(&self) -> String {
        let translator = self.translator;
        let Some(failure) = &self.failure else {
            return self
                .within
                .map(|key| translator.t(key, &[]))
                .unwrap_or_default();
        };
        let why = failure_text_in(translator, failure.as_ref(), self.source);
        match self.within {
            Some(key) => translator.t(key, &[("error", &why)]),
            None => why,
        }
    }

    /// The failure's own text, for the log; the sentence's key when there is no failure.
    fn detail(&self) -> String {
        match &self.failure {
            Some(failure) => failure.to_string(),
            None => self.within.unwrap_or_default().to_owned(),
        }
    }
}

/// `problem` in words; nothing when there is none.
pub fn said(problem: Option<&Problem>) -> String {
    problem.map(Problem::worded).unwrap_or_default()
}

/// The failure's own text, for the log (never the user's words).
impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail())
    }
}

impl fmt::Debug for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Problem")
            .field("failure", &self.detail())
            .field("source", &self.source)
            .field("within", &self.within)
            .finish_non_exhaustive()
    }
}

/// Two problems are one when they say the same of the same source: what the header would show is the same.
impl PartialEq for Problem {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
            && self.within == other.within
            && self.detail() == other.detail()
            && self.worded() == other.worded()
    }
}

impl Eq for Problem {}
