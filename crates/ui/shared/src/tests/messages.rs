/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.461463
+ Revised: 	2026/12/23 15:20:57.521203
*/

//! Messages, the notice that speaks once, the clipboard, and the favourite star that can't be saved.

use super::{told, window};
use crate::{
    clipboard, favourites,
    messages::{self, FailureNotice, Kind},
    settings::Saved,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::SettingsLocked;
use gpui::TestAppContext;
use std::time::Duration;
use tracing::Level;

/// The vault's failure was shown again on every redraw of the tab.
#[gpui::test]
fn regression_a_failure_notice_speaks_once_until_a_success_in_between(cx: &mut TestAppContext) {
    window(cx);
    let mut notice = FailureNotice::default();
    let said = |log: &str| log.matches("shown to user: down").count();
    let ((), log) = logs_at(Level::WARN, || {
        cx.update(|cx| {
            notice.failed("down", cx);
            notice.failed("down", cx);
        });
    });
    assert_eq!(said(&log), 1, "{log}");
    assert_eq!(told(cx), [(Kind::Failure, "down".to_owned())]);
    let ((), log) = logs_at(Level::WARN, || {
        cx.update(|cx| {
            notice.succeeded();
            notice.failed("down", cx);
        });
    });
    assert_eq!(said(&log), 1, "{log}");
}

#[gpui::test]
fn test_copying_to_the_clipboard_sets_it_and_says_so(cx: &mut TestAppContext) {
    window(cx);
    cx.update(|cx| clipboard::copy("ana@example.test".to_owned(), "Email", cx));
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("ana@example.test"));
    assert_eq!(cx.update(|cx| clipboard::read(cx)), copied);
    assert_eq!(told(cx), [(Kind::Done, "Email copied".to_owned())]);
}

#[gpui::test]
fn unit_three_messages_at_most_the_same_one_once_and_each_leaves_by_itself(
    cx: &mut TestAppContext,
) {
    window(cx);
    cx.update(|cx| {
        for text in ["one", "two", "one", "three", "four"] {
            messages::show(text, cx);
        }
        messages::outcome(Err("broken".to_owned()), cx);
    });
    let texts: Vec<_> = told(cx).into_iter().map(|(_, text)| text).collect();
    assert_eq!(texts, ["three", "four", "broken"]);
    cx.executor().advance_clock(Duration::from_secs(4));
    let failure = (Kind::Failure, "broken".to_owned());
    assert_eq!(told(cx), [failure], "a failure stays longer");
    cx.executor().advance_clock(Duration::from_secs(4));
    assert_eq!(told(cx), []);
}

#[gpui::test]
fn unit_a_favourite_that_cannot_be_saved_says_why(cx: &mut TestAppContext) {
    window(cx);
    let toggled = cx.update(|cx| favourites::toggle_favourite_store(7, |id| Ok(id == 7), cx));
    assert_eq!((toggled, told(cx)), (Saved::Yes, vec![]));
    let (refused, log) = logs_at(Level::ERROR, || {
        cx.update(|cx| favourites::toggle_favourite_store(7, |_| Err(SettingsLocked), cx))
    });
    assert_eq!(refused, Saved::No);
    assert!(log.contains("a favourite store failed"), "{log}");
    assert!(told(cx)[0].1.starts_with("Could not save the setting:"));
}

#[gpui::test]
fn unit_a_failure_already_logged_is_shown_and_not_logged_again(cx: &mut TestAppContext) {
    window(cx);
    let ((), log) = logs_at(Level::TRACE, || {
        cx.update(|cx| messages::failure("the vault is locked", cx));
    });
    assert!(!log.contains("the vault is locked"), "{log}");
    assert_eq!(
        told(cx),
        [(Kind::Failure, "the vault is locked".to_owned())]
    );
}
