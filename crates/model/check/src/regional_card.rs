/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:58:21.587712
+ Revised: 	2026/12/21 03:23:06.401569
*/

//! What a tournament's card says beside its buttons: the badges, type first (gone, new, changed, on now or how far
//! away, and when registration opens), and the day and month of its date block (the Python app's
//! `ui/views/regional_card.py`, without the drawing). The price and the distance follow the badges, as every tournament
//! card has them.

use crate::board::RegionalView;
use crate::recency::Recency;
use bounty_board_core::words::Words;
use bounty_board_i18n::Translator;
use jiff::Timestamp;
use jiff::civil::Date;

const TARGET: &str = "bounty_board::board";

/// What a badge of the card says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegionalBadge {
    /// Regional, Treasure Cup…: outlined, in capitals.
    Type(String),
    /// Gone from the site since then.
    Removed(Timestamp),
    /// First seen then.
    New(Timestamp),
    /// Last changed then.
    Changed(Timestamp),
    /// From its first day to its last.
    OnNow,
    /// So many days to go, in the colour of what is soon while within the days reminders are sent.
    Countdown { days: i64, soon: Soon },
    /// Registration opens then, or opened.
    Registration(Timestamp, Opened),
}

/// Whether a countdown is within the days reminders are sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Soon {
    Yes,
    No,
}

/// Whether registration has opened yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Yes,
    No,
}

/// What a card's badges are about at `now` (on the day `today`), reminders being sent `remind_days` ahead.
pub fn regional_badges(
    view: &RegionalView,
    (now, today): (Timestamp, Date),
    remind_days: i64,
) -> Vec<RegionalBadge> {
    let mut badges = vec![RegionalBadge::Type(view.tournament.clone())];
    badges.extend(view.removed_at.map(RegionalBadge::Removed));
    if view.is_new(now) {
        badges.push(RegionalBadge::New(view.first_seen));
    }
    let changed = view.last_changed_at.filter(|_| view.is_changed(now));
    badges.extend(changed.map(RegionalBadge::Changed));
    badges.extend(when_badge(view, today, remind_days));
    let registration = view.registration_opens_at.map(|opens| {
        let opened = if opens <= now {
            Opened::Yes
        } else {
            Opened::No
        };
        RegionalBadge::Registration(opens, opened)
    });
    badges.extend(registration);
    badges
}

/// ON NOW while it is on; else the days to go, unless it is over or undated.
fn when_badge(view: &RegionalView, today: Date, remind_days: i64) -> Option<RegionalBadge> {
    if view.is_ongoing(today) {
        return Some(RegionalBadge::OnNow);
    }
    let days = view.days_until(today).filter(|days| *days >= 0)?;
    let soon = if days <= remind_days {
        Soon::Yes
    } else {
        Soon::No
    };
    Some(RegionalBadge::Countdown { days, soon })
}

impl RegionalBadge {
    /// What it says, and its hint when it has one.
    pub fn words(&self, words: &Words<'_>) -> (String, Option<String>) {
        let tr = words.translator();
        let dated = |text: &str, hint: &str, when: Timestamp| {
            let when = words.local_stamp(when);
            (tr.t(text, &[]), Some(tr.t(hint, &[("when", &when)])))
        };
        match self {
            Self::Type(kind) => (
                kind.to_uppercase(),
                Some(tr.t("badge.tournament_type", &[])),
            ),
            Self::Removed(when) => dated("badge.removed", "badge.gone_from_site", *when),
            Self::New(when) => dated("badge.new", "badge.first_seen", *when),
            Self::Changed(when) => dated("badge.changed", "badge.changed_at", *when),
            Self::OnNow => (tr.t("badge.on_now", &[]), None),
            Self::Countdown { days, .. } => {
                (words.countdown(Some(*days)).unwrap_or_default(), None)
            }
            Self::Registration(opens, opened) => {
                let key = match opened {
                    Opened::Yes => "badge.registration_opened",
                    Opened::No => "badge.registration_opens",
                };
                let when = words.date(*opens, "day_month_time");
                (tr.t(key, &[("when", &when)]), None)
            }
        }
    }
}

/// Whether the card is drawn faded: gone from the site, or over by `today`.
pub fn is_faded(view: &RegionalView, today: Date) -> bool {
    view.removed_at.is_some() || view.is_past(today)
}

/// The day of the month, big, over the month in capitals, in `translator`'s language; a question mark while it is
/// undated.
pub fn date_block_words(translator: &Translator, view: &RegionalView) -> (String, String) {
    let Some(span) = view.span else {
        return ("?".to_owned(), String::new());
    };
    let month = translator
        .format_date(span.start.into(), "month")
        .unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "the month of {} can't be shown: {error}", span.start);
            span.start.strftime("%b").to_string()
        });
    (span.start.day().to_string(), month.to_uppercase())
}
