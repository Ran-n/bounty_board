/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:07.888860
+ Revised: 	2026/12/20 15:58:07.888860
*/

//! The licence in words: each status in every language, and its standing in Settings.

use crate::{
    LicenceKind, LicenceStatus, LicenceWords, Tone,
    testing::{CANONICAL, FakeLicenceRecord, KEY, LicenceWorld},
    words::{SUPPORT_EMAIL, tone_of, words},
};
use bounty_board_core::Clock;
use bounty_board_i18n::{LANGUAGES, Translator};
use jiff::{SignedDuration, ToSpan, tz::TimeZone};
use std::time::Duration;

fn english(translator: &Translator) -> LicenceWords<'_> {
    LicenceWords::new(translator, TimeZone::UTC)
}

#[test]
fn test_every_outcome_has_words_in_every_language() {
    let translator = Translator::bundled();
    let words = english(&translator);
    for (code, _) in LANGUAGES {
        translator.choose(code);
        let asked = words.status_text(&LicenceStatus::of(LicenceKind::NeedsActivation));
        for kind in LicenceKind::ALL {
            let status = LicenceStatus {
                retry_after: Some(Duration::from_secs(180)),
                ..LicenceStatus::of(kind)
            };
            let text = words.status_text(&status);
            assert!(!text.is_empty(), "{code} {kind}");
            assert!(!text.contains("licence.status"), "{code} {kind}: {text}");
            assert!(!text.contains('{'), "{code} {kind}: {text}");
            let asks = [
                LicenceKind::Licensed,
                LicenceKind::NeedsActivation,
                LicenceKind::NeedsCheck,
            ];
            if !asks.contains(&kind) {
                assert_ne!(text, asked, "{code} {kind}");
            }
        }
    }
}

#[test]
fn unit_a_wait_is_said_in_whole_minutes_and_one_at_least() {
    let translator = Translator::bundled();
    let words = english(&translator);
    for (wait, minutes) in [
        (None, 1),
        (Some(0), 1),
        (Some(20), 1),
        (Some(90), 2),
        (Some(150), 2),
        (Some(600), 10),
    ] {
        let status = LicenceStatus {
            retry_after: wait.map(Duration::from_secs),
            ..LicenceStatus::of(LicenceKind::RateLimited)
        };
        let expected = format!("Too many attempts. Try again in {minutes} min.");
        assert_eq!(words.status_text(&status), expected, "{wait:?}");
    }
}

#[test]
fn unit_an_ended_licence_says_the_day_when_it_is_known() {
    let translator = Translator::bundled();
    let words = english(&translator);
    let ended = "2026-10-06T10:00:00Z".parse().expect("a time");
    let mut status = LicenceStatus::of(LicenceKind::Expired);
    assert!(
        words
            .status_text(&status)
            .starts_with("This licence has ended.")
    );
    status.licence_expires_at = Some(ended);
    let date = words.date(ended);
    let text = words.status_text(&status);
    assert_eq!(
        text,
        format!("This licence ended on {date}. To extend it, write to {SUPPORT_EMAIL}.")
    );
}

#[test]
fn unit_only_being_asked_for_something_is_no_problem() {
    for kind in LicenceKind::ALL {
        let plain = matches!(kind, LicenceKind::NeedsActivation | LicenceKind::NeedsCheck);
        let expected = if plain { Tone::Plain } else { Tone::Problem };
        assert_eq!(tone_of(kind), expected, "{kind}");
    }
}

#[test]
fn unit_the_standing_says_which_licence_until_when_and_how_long_offline() {
    let translator = Translator::bundled();
    let words = english(&translator);
    let world = LicenceWorld::new();
    let licence = world.licensed();
    let standing = words.standing(&licence.status(), licence.server_time());
    assert_eq!(standing.headline, "Active · permanent");
    assert_eq!(standing.tone, Tone::Plain);
    let until = words.date(world.clock.now() + SignedDuration::from_hours(30 * 24));
    let offline =
        format!("Works without internet until {until}; it renews itself whenever you're online.");
    assert_eq!(standing.offline, Some((offline, Tone::Plain)));
    world.clock.advance((26 * 24).hours());
    let standing = words.standing(&licence.status(), licence.server_time());
    let warning = format!(
        "Connect to the internet before {until}, or Bounty Board will stop until it can confirm its licence."
    );
    assert_eq!(standing.offline, Some((warning, Tone::Problem)));
}

/// As from a server that says nothing of it: nothing is said under the headline.
#[test]
fn test_a_licence_without_an_offline_date_shows_no_offline_line() {
    let translator = Translator::bundled();
    let words = english(&translator);
    let status = LicenceStatus::of(LicenceKind::Licensed);
    let standing = words.standing(&status, jiff::Timestamp::UNIX_EPOCH);
    assert_eq!(standing.headline, "Active · permanent");
    assert_eq!((standing.tone, standing.offline), (Tone::Plain, None));
}

#[test]
fn unit_a_test_licence_is_called_one_and_says_when_it_ends() {
    let translator = Translator::bundled();
    let words = english(&translator);
    let world = LicenceWorld::new();
    let ends = world.clock.now() + SignedDuration::from_hours(60 * 24);
    let record = FakeLicenceRecord {
        test: true,
        expires_at: Some(ends),
        ..FakeLicenceRecord::default()
    };
    world.server.set_licence(CANONICAL, record);
    let licence = world.licence();
    let status = licence.activate(KEY).expect("activates");
    let standing = words.standing(&status, licence.server_time());
    let date = words.date(ends);
    assert_eq!(standing.headline, format!("Test licence · ends on {date}"));
}

#[test]
fn unit_a_licence_that_does_not_hold_says_why_and_nothing_of_the_internet() {
    let words = words(); // the words of the app itself, whose language other tests leave alone
    let status = LicenceStatus::of(LicenceKind::Revoked);
    let standing = words.standing(&status, jiff::Timestamp::UNIX_EPOCH);
    assert_eq!(standing.headline, words.status_text(&status));
    assert_eq!((standing.tone, standing.offline), (Tone::Problem, None));
}
