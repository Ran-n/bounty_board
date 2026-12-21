/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.733677
+ Revised: 	2026/12/21 14:16:45.733677
*/

//! A problem is kept as the failure it was and worded when it is shown: the header follows a change of language, and
//! the log keeps the failure's own text.

use super::world::World;
use crate::bug::Bug;
use crate::problem::{Problem, said};
use crate::scheduler::Trouble;
use bounty_board_core::failures::{Source, SourceError};
use bounty_board_core::store::StoreError;
use bounty_board_i18n::Translator;

fn speaking(language: &str) -> &'static Translator {
    let translator: &'static Translator = Box::leak(Box::new(Translator::bundled()));
    translator.choose(language);
    translator
}

fn unreachable_tcg_plus(translator: &'static Translator) -> Problem {
    Problem::new(
        SourceError::Unreachable("tcg down".to_owned()),
        Source::TcgPlus,
    )
    .within("failure.store_events")
    .in_words_of(translator)
}

/// Python worded the header's error when the read failed: after a change of language it stayed in the old one.
#[test]
fn regression_the_header_error_follows_a_change_of_language() {
    let w = World::new();
    let translator = speaking("es");
    w.scheduler
        .set_error(Trouble::Stores, Some(unreachable_tcg_plus(translator)));
    let spanish = w.scheduler.last_error();
    assert!(spanish.starts_with("Eventos de tienda: "), "{spanish}");
    translator.choose("en");
    assert_eq!(w.scheduler.last_error(), super::support::STORE_DOWN);
}

#[test]
fn unit_a_problem_says_its_failure_within_its_sentence_and_logs_its_detail() {
    let english = speaking("en");
    let problem = unreachable_tcg_plus(english);
    assert_eq!(problem.worded(), super::support::STORE_DOWN);
    assert_eq!(problem.to_string(), "tcg down");
    assert!(format!("{problem:?}").contains("tcg down"));
    let alone = Problem::new(
        StoreError::Failed("locked".to_owned()),
        Source::OfficialSite,
    );
    assert_eq!(alone.worded(), super::support::BUG);
    assert_eq!(alone.to_string(), "the database failed: locked");
}

#[test]
fn unit_a_problem_of_only_a_sentence_says_it() {
    let english = speaking("en");
    let cut =
        Problem::said_by("failure.store_events_truncated", Source::TcgPlus).in_words_of(english);
    assert!(
        cut.worded().contains("too many results"),
        "{}",
        cut.worded()
    );
    assert_eq!(cut.to_string(), "failure.store_events_truncated");
    assert_eq!(said(Some(&cut)), cut.worded());
    assert_eq!(said(None), "");
}

#[test]
fn unit_two_problems_are_one_when_they_say_the_same_of_the_same_source() {
    let english = speaking("en");
    let bug =
        |text: &str| Problem::new(Bug(text.to_owned()), Source::OfficialSite).in_words_of(english);
    assert_eq!(bug("a"), bug("a"));
    assert_ne!(bug("a"), bug("b"));
    assert_ne!(bug("a"), bug("a").within("failure.products"));
    let elsewhere = Problem::new(Bug("a".to_owned()), Source::TcgPlus).in_words_of(english);
    assert_ne!(bug("a"), elsewhere);
}
