/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:21.313776
+ Revised: 	2026/12/15 16:30:22.643503
*/

//! The fakes the crates above this one test with: they keep what the database keeps, in its order.

use crate::ports::{EventSource, EventStore, Events, PrizeStore, Prizes};
use crate::prizes::{PrizePicture, PrizeTier};
use crate::testing::{EventsState, FakeEventSource, MemoryEventStore, MemoryUow, prizes};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::events::{EventPage, FieldChange};
use bounty_board_core::failures::SourceError;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::{EVENTS_URL, REG_URL, page, regional, start};
use jiff::{SignedDuration, Timestamp};

fn later(minutes: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_mins(minutes))
        .unwrap_or_else(|error| panic!("{error}"))
}

fn change(field: &str, old: &str, new: &str) -> FieldChange {
    FieldChange::new(field, old, new)
}

#[test]
fn unit_event_pages_are_added_changed_removed_and_restored() -> Result<(), StoreError> {
    let mut store = MemoryEventStore::default();
    assert!(store.is_empty()?);
    let added = Diff {
        added: vec![page(REG_URL), page("https://example.test/b")],
        ..Diff::default()
    };
    store.apply_page_diff(&added, start())?;
    let renamed = renamed(REG_URL);
    let matched = Diff {
        matched: vec![Match {
            key: REG_URL.to_owned(),
            value: renamed.clone(),
            changes: vec![change("title", "Regionals A", "Renamed")],
            restored: false,
        }],
        removed: vec!["https://example.test/b".to_owned()],
        ..Diff::default()
    };
    store.apply_page_diff(&matched, later(1))?;
    let stored = store.stored_pages()?;
    assert_eq!(stored[REG_URL].page, renamed);
    assert!(stored["https://example.test/b"].removed && !stored[REG_URL].removed);
    let pages = store.pages()?;
    assert_eq!(pages[0].last_changed_at, Some(later(1)));
    assert_eq!(
        (pages[1].removed_at, pages[1].last_changed_at),
        (Some(later(1)), None)
    );
    store.add_page_changes(REG_URL, &[change("period", "2026", "2027")], later(2))?;
    let changes = store.page_changes(REG_URL)?;
    assert_eq!(
        changes.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        [later(2), later(1)]
    );
    assert!(!store.is_empty()?);
    Ok(())
}

fn renamed(url: &str) -> bounty_board_core::events::EventPage {
    bounty_board_core::events::EventPage {
        title: "Renamed".to_owned(),
        ..page(url)
    }
}

#[test]
fn unit_a_change_to_a_page_or_tournament_never_stored_is_refused() {
    let mut store = MemoryEventStore::default();
    let missing_page = Diff {
        removed: vec!["https://example.test/none".to_owned()],
        ..Diff::default()
    };
    assert!(matches!(
        store.apply_page_diff(&missing_page, start()),
        Err(StoreError::Missing(_))
    ));
    let missing_regional: Diff<i64, _> = Diff {
        removed: vec![7],
        ..Diff::default()
    };
    assert!(
        store
            .apply_regional_diff(&missing_regional, start())
            .is_err()
    );
    let unknown_match = Diff {
        matched: vec![Match {
            key: 9,
            value: regional(),
            changes: Vec::new(),
            restored: false,
        }],
        ..Diff::default()
    };
    assert!(store.apply_regional_diff(&unknown_match, start()).is_err());
}

#[test]
fn unit_tournaments_keep_their_ids_changes_and_removal() -> Result<(), StoreError> {
    let mut store = MemoryEventStore::default();
    let other = bounty_board_core::events::Regional {
        page_url: "https://example.test/other".to_owned(),
        ..regional()
    };
    let added = Diff {
        added: vec![regional(), other],
        ..Diff::default()
    };
    assert_eq!(store.apply_regional_diff(&added, start())?, [1, 2]);
    let moved = bounty_board_core::events::Regional {
        venue: "Hall, Vigo, Spain".to_owned(),
        ..regional()
    };
    let changed = Diff {
        matched: vec![Match {
            key: 1,
            value: moved.clone(),
            changes: vec![change("venue", "IFA, Elx, Spain", "Hall, Vigo, Spain")],
            restored: false,
        }],
        removed: vec![2],
        ..Diff::default()
    };
    assert!(store.apply_regional_diff(&changed, later(5))?.is_empty());
    let stored = store.stored_regionals(REG_URL)?;
    assert_eq!(
        (stored.len(), stored[0].id, &stored[0].regional),
        (1, 1, &moved)
    );
    let tracked = store.regionals()?;
    assert_eq!(tracked[0].last_changed_at, Some(later(5)));
    assert_eq!(tracked[1].removed_at, Some(later(5)));
    assert_eq!(store.last_change(1, "venue")?, Some(later(5)));
    assert_eq!(store.last_change(1, "date_text")?, None);
    assert_eq!(store.changes(1)?.len(), 1);
    Ok(())
}

#[test]
fn unit_prize_tables_and_galleries_are_replaced_and_dropped_when_empty() -> Result<(), StoreError> {
    let mut state = EventsState::default();
    let store = &mut state.prizes;
    store.replace(REG_URL, &prizes())?;
    store.replace_pictures(REG_URL, &[PrizePicture::new("Mat", &["a"])])?;
    assert_eq!(store.all()?[REG_URL], prizes());
    assert_eq!(store.pictures()?[REG_URL].len(), 1);
    store.replace(REG_URL, &[])?;
    store.replace_pictures(REG_URL, &[])?;
    assert!(store.all()?.is_empty() && store.pictures()?.is_empty());
    Ok(())
}

#[test]
fn unit_a_transaction_changes_nothing_until_committed() -> Result<(), StoreError> {
    let world = MemoryUow::new(EventsState::default());
    let shared = world.clone();
    let mut work = world.begin()?;
    work.prizes()
        .replace(REG_URL, &[PrizeTier::new("Top 8", &["Pack"])])?;
    work.events().add_page_changes(REG_URL, &[], start())?;
    drop(work);
    assert!(shared.state().prizes.tables.is_empty(), "rolled back");
    let mut work = world.begin()?;
    work.prizes().replace(REG_URL, &prizes())?;
    work.commit()?;
    assert_eq!(shared.state().prizes.tables[REG_URL], prizes());
    world.fail_with(Some(StoreError::Failed("locked".to_owned())));
    assert!(world.begin().is_err());
    world.fail_with(None);
    assert!(world.begin().is_ok());
    Ok(())
}

#[test]
fn unit_the_fake_site_answers_what_it_was_given() {
    let site = FakeEventSource::default();
    assert_eq!(site.events_url(), EVENTS_URL);
    assert_eq!(site.fetch_event_pages().ok(), Some(Vec::new()));
    let treasure = page("https://example.test/treasure-cup");
    let pages = vec![
        page("https://example.test/other"),
        treasure.clone(),
        page(REG_URL),
    ];
    give_answers(&site, &pages, &treasure);
    assert_eq!(site.fetch_event_pages().ok(), Some(pages.clone()));
    assert_eq!(
        site.tournament_pages(&pages),
        [REG_URL.to_owned(), treasure.url.clone()]
    );
    let found = site.fetch_regionals(REG_URL).unwrap_or_default();
    assert_eq!(
        (found.regionals.len(), found.missed, found.prizes),
        (1, 2, prizes())
    );
    assert!(site.fetch_regionals(&treasure.url).is_err());
    assert!(
        site.fetch_regionals("https://example.test/none")
            .is_ok_and(|p| p.regionals.is_empty())
    );
    assert_eq!(site.fetch_locations(REG_URL).ok().map(|l| l.len()), Some(1));
    assert_eq!(site.fetch_locations(&treasure.url).ok(), Some(Vec::new()));
    assert_eq!(site.located(), [REG_URL.to_owned(), treasure.url]);
}

fn give_answers(site: &FakeEventSource, pages: &[EventPage], treasure: &EventPage) {
    let (pages, treasure) = (pages.to_vec(), treasure.clone());
    site.set(|answers| {
        answers.pages = Some(Ok(pages.clone()));
        answers
            .regionals
            .insert(REG_URL.to_owned(), Ok(vec![regional()]));
        answers.regionals.insert(
            treasure.url.clone(),
            Err(SourceError::Missing("gone".to_owned())),
        );
        answers.missed.insert(REG_URL.to_owned(), 2);
        answers
            .locations
            .insert(REG_URL.to_owned(), Ok(vec!["Hall, Elx, Spain".to_owned()]));
    });
}

/// The site check the tests seed with stores what the check stores, and skips what it skips.
#[test]
fn unit_a_site_check_stores_pages_tournaments_and_prizes() -> Result<(), StoreError> {
    let other = "https://example.test/events/treasure-b.html";
    let broken = "https://example.test/events/regional-c.html";
    let (world, source) = (
        MemoryUow::new(EventsState::default()),
        FakeEventSource::default(),
    );
    source.set(|site| {
        site.pages = Some(Ok(vec![page(REG_URL), page(other), page(broken)]));
        site.regionals
            .insert(REG_URL.to_owned(), Ok(vec![regional()]));
        let elsewhere = crate::testing::prize_pictures()[..1].to_vec();
        site.pictures.insert(REG_URL.to_owned(), elsewhere);
        site.prizes.insert(other.to_owned(), Vec::new());
        let unread = SourceError::Unreachable("down".to_owned());
        site.regionals.insert(broken.to_owned(), Err(unread));
    });
    let (stored, logged) = bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || {
        crate::testing::store_site(&world, &source, start())
    });
    stored?;
    let unread = format!("bounty_board::check_site: tournament page {broken} unreadable: down");
    assert!(logged.contains(&unread), "{logged}");
    let mut state = world.state();
    assert_eq!(state.events.pages()?.len(), 3);
    let stored = state.events.regionals()?;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].regional, regional());
    assert_eq!(state.prizes.all()?.keys().collect::<Vec<_>>(), [REG_URL]);
    let galleries = state.prizes.pictures()?;
    assert_eq!(galleries[REG_URL], crate::testing::prize_pictures()[..1]);
    // a page that lists tournaments but no prize table keeps no gallery
    source.set(|site| {
        site.regionals
            .insert(other.to_owned(), Ok(vec![regional()]));
    });
    crate::testing::store_site(&world, &source, later(1))?;
    assert!(!world.state().prizes.pictures()?.contains_key(other));
    Ok(())
}

#[test]
fn unit_a_site_check_without_the_events_list_stores_nothing() {
    let (world, source) = (
        MemoryUow::new(EventsState::default()),
        FakeEventSource::default(),
    );
    source.set(|site| site.pages = Some(Err(SourceError::Unreachable("down".to_owned()))));
    let stored = crate::testing::store_site(&world, &source, start());
    assert_eq!(
        stored,
        Err(StoreError::Failed("the events list: down".to_owned()))
    );
    assert!(
        world
            .state()
            .events
            .pages()
            .is_ok_and(|pages| pages.is_empty())
    );
}

#[test]
fn unit_a_test_can_change_the_committed_state_directly() {
    let world = MemoryUow::new(EventsState::default());
    let gallery = crate::testing::prize_pictures();
    world.update(|state| {
        state
            .prizes
            .galleries
            .insert(REG_URL.to_owned(), gallery.clone())
    });
    assert_eq!(world.state().prizes.galleries.get(REG_URL), Some(&gallery));
}
