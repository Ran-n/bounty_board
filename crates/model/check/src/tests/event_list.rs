/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:46:01.591177
+ Revised: 	2026/12/20 15:43:08.768823
*/

//! What the All events tab lists: the two orders, the filters, the levels offered and the badges.

use super::support::kind_of;
use crate::card_rows::{CardBadge, CardRow, card_rows, columns_for};
use crate::event_list::{EventGroup, EventList, event_badges};
use bounty_board_core::events::EventPage;
use bounty_board_core::option_filter::Toggle;
use bounty_board_core::testing::start;
use bounty_board_core::tracking::TrackedPage;
use bounty_board_core::words::Words;
use bounty_board_i18n::Translator;
use bounty_board_settings::view_state::EventFilters;
use jiff::civil::{Date, date};
use jiff::{ToSpan, tz::TimeZone};

const TODAY: Date = date(2026, 10, 4);

fn tracked(title: &str, kind: &str, period: &str) -> TrackedPage {
    let page = EventPage {
        period: period.to_owned(),
        ..kind_of(&format!("https://example.test/{title}"), title, kind)
    };
    TrackedPage {
        page,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
    }
}

fn pages() -> Vec<TrackedPage> {
    vec![
        tracked("Store Vol. 4", "Tournament", "October 1 – 31, 2026"),
        tracked("Pirates League", "Official Shop Only", "Sep – Nov, 2026"),
        tracked("Open Cup", "Tournament", "September 2026 onwards"),
        tracked(
            "Treasure Cup December",
            "Tournament",
            "December 2026 onwards",
        ),
        tracked("Finals 2", "Tournament", "January 2027"),
        tracked("Finals 1", "Tournament", "July 2026"),
        tracked("Treasure Cup August", "Tournament", "August 2026"),
        tracked("Spiel Essen", "Convention Event", "To be announced"),
    ]
}

fn list(pages: &[TrackedPage]) -> EventList {
    let mut list = EventList::new(&EventFilters::default());
    list.offer_levels_of(pages);
    list
}

fn titled(list: &EventList, pages: &[TrackedPage]) -> Vec<(EventGroup, Vec<String>)> {
    let groups = list.groups(pages, TODAY).into_iter();
    let titles = |pages: Vec<TrackedPage>| pages.into_iter().map(|p| p.page.title).collect();
    groups
        .map(|(group, pages)| (group, titles(pages)))
        .collect()
}

fn titles(list: &EventList, pages: &[TrackedPage]) -> Vec<String> {
    let groups = titled(list, pages).into_iter();
    groups.flat_map(|(_, titles)| titles).collect()
}

#[test]
fn unit_events_are_grouped_by_date_each_group_in_its_own_order() {
    let pages = pages();
    let expected = [
        (
            EventGroup::ComingUp,
            vec!["Treasure Cup December", "Finals 2"],
        ),
        // Ending soonest first, the open-ended one last.
        (
            EventGroup::OnNow,
            vec!["Store Vol. 4", "Pirates League", "Open Cup"],
        ),
        (EventGroup::Over, vec!["Treasure Cup August", "Finals 1"]),
        (EventGroup::NoDate, vec!["Spiel Essen"]),
    ];
    let expected = expected.map(|(group, titles)| {
        let titles: Vec<String> = titles.into_iter().map(str::to_owned).collect();
        (group, titles)
    });
    assert_eq!(titled(&list(&pages), &pages), expected);
}

#[test]
fn unit_the_newest_first_seen_leads_the_published_order() {
    let mut pages = pages();
    pages[3].first_seen = start() + 24.hours();
    let mut list = list(&pages);
    list.order.switch();
    let groups = titled(&list, &pages);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].0, EventGroup::RecentlyPublished);
    let first = [
        "Treasure Cup December",
        "Store Vol. 4",
        "Pirates League",
        "Open Cup",
    ];
    assert_eq!(groups[0].1[..4], first, "then the site's own order");
}

#[test]
fn unit_removed_events_show_when_asked_the_latest_gone_first() {
    let mut pages = pages();
    pages[0].removed_at = Some(start());
    pages[6].removed_at = Some(start() + 1.hours());
    let mut list = list(&pages);
    assert_eq!(titles(&list, &pages).len(), 6);
    list.show_removed = true;
    let groups = titled(&list, &pages);
    let gone = ["Treasure Cup August", "Store Vol. 4"].map(str::to_owned);
    assert_eq!(groups.last(), Some(&(EventGroup::Removed, gone.to_vec())));
}

#[test]
fn unit_events_are_searched_by_title_kind_and_period_whatever_the_case() {
    let pages = pages();
    let mut list = list(&pages);
    for (query, found) in [
        ("  FINALS ", vec!["Finals 2", "Finals 1"]),
        ("shop only", vec!["Pirates League"]),
        ("announced", vec!["Spiel Essen"]),
        ("nothing like this", vec![]),
    ] {
        query.clone_into(&mut list.query);
        assert_eq!(titles(&list, &pages), found, "{query}");
    }
}

#[test]
fn unit_levels_are_offered_smallest_first_and_narrow_the_list() {
    let pages = pages();
    let mut list = list(&pages);
    let offered = [
        "store",
        "official_shop",
        "regional",
        "major",
        "convention",
        "other",
    ];
    assert_eq!(list.levels.options(), offered);
    list.levels.toggle(Toggle::All);
    assert!(titles(&list, &pages).is_empty());
    list.levels.toggle(Toggle::Option("convention"));
    assert_eq!(titles(&list, &pages), ["Spiel Essen"]);
    list.offer_levels_of(&pages[..1]);
    assert_eq!(list.levels.options(), ["store"]);
}

#[test]
fn unit_the_events_filters_are_left_and_found_the_same() {
    let saved = EventFilters {
        query: "cup".to_owned(),
        show_removed: true,
        order: "published".to_owned(),
        levels: Some(vec!["major".to_owned()]),
    };
    assert_eq!(EventList::new(&saved).saved(), saved);
    let unknown = EventFilters {
        order: "by_colour".to_owned(),
        ..EventFilters::default()
    };
    assert_eq!(EventList::new(&unknown).order.current(), "soon");
}

#[test]
fn unit_an_event_is_badged_removed_new_and_changed_then_by_kind() {
    let mut page = tracked("Cup", "Tournament, , Fest ", "2026");
    page.removed_at = Some(start());
    page.last_changed_at = Some(start());
    let kinds = ["Tournament", "Fest"].map(|kind| CardBadge::Other(kind.to_owned()));
    let states = [
        CardBadge::Removed(start()),
        CardBadge::New(start()),
        CardBadge::Changed(start()),
    ];
    let week = start() + (7 * 24).hours();
    for (now, states) in [(week, &states[..]), (week + 1.seconds(), &states[..1])] {
        let expected = [states, &kinds[..]].concat();
        assert_eq!(event_badges(&page, now), expected, "{now}");
    }
}

#[test]
fn unit_a_badge_says_its_word_and_hints_since_when() {
    let translator = Translator::bundled();
    translator.choose("en");
    let words = Words::new(&translator, TimeZone::UTC);
    let said = |badge: CardBadge| badge.words(&words);
    let when = words.local_stamp(start());
    for (badge, text, hint) in [
        (CardBadge::Removed(start()), "REMOVED", "Gone since"),
        (CardBadge::New(start()), "NEW", "First seen"),
        (CardBadge::Changed(start()), "CHANGED", "Changed"),
    ] {
        let hint = format!("{hint} {when}");
        assert_eq!(said(badge), (text.to_owned(), Some(hint)));
    }
    assert_eq!(said(CardBadge::Countdown(3)), ("in 3d".to_owned(), None));
    let category = said(CardBadge::Category("decks".to_owned()));
    let hint = Some("Product category".to_owned());
    assert_eq!(category, ("Decks".to_owned(), hint));
    let other = CardBadge::Other("Fest".to_owned());
    assert_eq!(said(other), ("Fest".to_owned(), None));
}

#[test]
fn unit_cards_fill_rows_under_the_title_of_their_group() {
    let groups = vec![("a", vec![1, 2, 3]), ("none", vec![]), ("b", vec![4])];
    let rows = card_rows(groups.clone(), 2);
    let expected = [
        CardRow::Title("a", 3),
        CardRow::Cards(vec![1, 2]),
        CardRow::Cards(vec![3]),
        CardRow::Title("b", 1),
        CardRow::Cards(vec![4]),
    ];
    assert_eq!(rows, expected);
    assert_eq!(card_rows(groups, 0).len(), 6, "at least one to a row");
}

#[test]
fn unit_a_wider_window_takes_more_cards_side_by_side() {
    let steps = [(768.0, 2), (1200.0, 3)];
    for (width, columns) in [(400.0, 1), (767.9, 1), (768.0, 2), (1199.0, 2), (3000.0, 3)] {
        assert_eq!(columns_for(width, &steps), columns, "{width}");
    }
}

#[test]
fn unit_every_groups_title_is_in_the_catalog() {
    let titled = [
        (EventGroup::RecentlyPublished, "Recently published"),
        (EventGroup::ComingUp, "Coming up"),
        (EventGroup::OnNow, "On now"),
        (EventGroup::Over, "Over"),
        (EventGroup::NoDate, "No date"),
        (EventGroup::Removed, "Removed"),
    ];
    let translator = Translator::bundled();
    translator.choose("en");
    for (group, title) in titled {
        assert_eq!(translator.t(group.key(), &[]), title);
    }
}
