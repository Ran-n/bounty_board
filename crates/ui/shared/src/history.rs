/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.073376
+ Revised: 	2026/12/20 17:50:16.573162
*/

//! What changed and when, under a tournament, a store event or a product.

use crate::{
    controls::{SelectableText, panel, part},
    style::SMALL,
};
use bounty_board_alerts::text::AlertText;
use bounty_board_core::{events::FieldChange, words::words};
use bounty_board_i18n::t;
use gpui::{App, Div, ParentElement, SharedString, Styled, px};
use jiff::Timestamp;

/// A line per change, with when it was seen, each to be selected and copied; says so when there is none. `id` is
/// unique in the window, and the lines are called `<id>-0`, `<id>-1`…
pub fn history_panel(
    id: impl Into<SharedString>,
    history: &[(Timestamp, FieldChange)],
    cx: &App,
) -> Div {
    let id = id.into();
    let panel = panel(cx).mt(px(4.0)).text_size(px(SMALL));
    let lines = history_lines(history);
    if lines.is_empty() {
        return panel.child(t("history.none"));
    }
    let line = |(at, line)| SelectableText::new(part(&id, at), line);
    panel.children(lines.into_iter().enumerate().map(line))
}

/// The lines of [`history_panel`].
pub(crate) fn history_lines(history: &[(Timestamp, FieldChange)]) -> Vec<String> {
    let (words, text) = (words(), AlertText::shared());
    let line = |(at, change): &(Timestamp, FieldChange)| {
        format!("{}  {}", words.local_stamp(*at), text.change_line(change))
    };
    history.iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::history_lines;
    use bounty_board_core::{events::FieldChange, words::words};

    #[test]
    fn unit_a_change_says_when_and_from_what_to_what() {
        let at = "2026-11-14T10:00:00Z".parse().expect("a moment");
        let change = FieldChange {
            field: "venue".to_owned(),
            old: "Hall A".to_owned(),
            new: "Hall B".to_owned(),
        };
        let lines = history_lines(&[(at, change)]);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with(&words().local_stamp(at)), "{lines:?}");
        assert!(lines[0].contains("Hall A → Hall B"), "{lines:?}");
    }
}
