/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:50:33.864535
+ Revised: 	2026/12/20 16:31:47.735392
*/

//! What the tab lists and remembers: the ported cases of `tests/ui/test_events.py`, and the two of the view tests about
//! this tab.

use super::made_up::{World, six};
use crate::EventsTab;
use bounty_board_core::{
    events::EventPage, log_capture::logs, option_filter::Toggle, store::StoreError,
    tracking::TrackedPage,
};
use bounty_board_settings::{LoadProblem, SettingsRepository};
use bounty_board_ui_shared::{driver::Inspect, fields::InputEvent, messages::messages, tab::Tab};
use gpui::{Entity, TestAppContext, VisualTestContext};
use jiff::ToSpan;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

type Titled = (String, Vec<String>);

/// The tab on `world` in a window, its pages read, in English.
fn tab<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<EventsTab>, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let services = world.services();
    let (tab, cx) = cx.add_window_view(|window, cx| EventsTab::new(services, window, cx));
    read(&tab, cx);
    (tab, cx)
}

/// Reads the pages again and waits until they are shown, or why not.
fn read(tab: &Entity<EventsTab>, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.refresh(cx));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        if !tab.read_with(cx, |tab, _| tab.loader.busy()) {
            return;
        }
        assert!(Instant::now() < deadline, "the pages were never read");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn told(tab: &Entity<EventsTab>, cx: &mut VisualTestContext) -> Value {
    cx.update(|window, cx| tab.read(cx).inspect(window, cx))
}

fn groups(tab: &Entity<EventsTab>, cx: &mut VisualTestContext) -> Vec<Titled> {
    let groups = told(tab, cx)["groups"].take();
    serde_json::from_value(groups).expect("titles, each with its cards'")
}

fn titled(title: &str, cards: &[&str]) -> Titled {
    (
        title.to_owned(),
        cards.iter().map(|&card| card.to_owned()).collect(),
    )
}

fn badges(tab: &Entity<EventsTab>, title: &str, cx: &mut VisualTestContext) -> Vec<String> {
    let badges = told(tab, cx)["badges"][title].take();
    serde_json::from_value(badges).expect("the card's badges")
}

fn switch_order(tab: &Entity<EventsTab>, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.change(|list| list.order.switch(), cx));
}

fn toggle(tab: &Entity<EventsTab>, key: &str, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| {
        tab.change(|list| list.levels.toggle(Toggle::of(key)), cx);
    });
}

fn search(tab: &Entity<EventsTab>, text: &str, cx: &mut VisualTestContext) {
    let field = tab.read_with(cx, |tab, _| tab.search.clone());
    field.update(cx, |field, cx| {
        field.set_text(text, cx);
        cx.emit(InputEvent::Changed);
    });
    cx.run_until_parked();
}

fn leave_search(tab: &Entity<EventsTab>, event: InputEvent, cx: &mut VisualTestContext) {
    let field = tab.read_with(cx, |tab, _| tab.search.clone());
    field.update(cx, |_, cx| cx.emit(event));
    cx.run_until_parked();
}

#[gpui::test]
fn test_soon_to_happen_groups_by_date(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(six()), cx);
    let coming = ["Treasure Cup December 2026", "Finals Season 2"];
    let on_now = ["Store Tournament Vol. 4", "Pirates League Official Shop"];
    let expected = [
        titled("Coming up · 2", &coming),
        titled("On now · 2", &on_now),
        titled("Over · 1", &["Treasure Cup August 2026"]),
        titled("No date · 1", &["Spiel Essen"]),
    ];
    assert_eq!(groups(&tab, cx), expected);
}

#[gpui::test]
fn test_recently_published_puts_the_newest_first_seen_first(cx: &mut TestAppContext) {
    let world = World::new(six());
    world.clock.advance(24.hours());
    let mut added = six().remove(3);
    added.page.url = "https://example.test/events/new.html".to_owned();
    added.page.title = "Store Championship".to_owned();
    added.first_seen += 24.hours();
    let pages: Vec<TrackedPage> = six().into_iter().chain([added]).collect();
    world.data.returns(Ok(pages));
    let (tab, cx) = tab(&world, cx);
    switch_order(&tab, cx);
    // Then the rest, first seen together, in the order the site lists them.
    let mut expected = vec!["Store Championship".to_owned()];
    expected.extend(six().into_iter().map(|p| p.page.title));
    let title = "Recently published · 7".to_owned();
    assert_eq!(groups(&tab, cx), [(title, expected)]);
    assert_eq!(world.settings.current().view.events.order, "published");
}

#[gpui::test]
fn test_removed_pages_come_last_in_their_own_group(cx: &mut TestAppContext) {
    let world = World::new(six());
    let mut pages = six();
    pages[4].removed_at = Some(pages[4].first_seen + 1.hours());
    world.data.returns(Ok(pages));
    let (tab, cx) = tab(&world, cx);
    let gone = titled("Removed · 1", &["Treasure Cup August 2026"]);
    assert!(!groups(&tab, cx).contains(&gone), "only when asked for");
    tab.update(cx, |tab, cx| {
        tab.change(|list| list.show_removed = true, cx)
    });
    assert_eq!(groups(&tab, cx).last(), Some(&gone));
}

#[gpui::test]
fn test_level_chips_offer_the_levels_present_and_narrow_the_list(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (tab, cx) = tab(&world, cx);
    let offered = [
        "Local store",
        "Official Shop",
        "Regional",
        "Major",
        "Convention",
    ];
    assert_eq!(told(&tab, cx)["levels"], json!(offered));
    toggle(&tab, "*", cx); // none
    toggle(&tab, "store", cx);
    let store = titled("On now · 1", &["Store Tournament Vol. 4"]);
    assert_eq!(groups(&tab, cx), [store]);
    let saved = world.settings.current().view.events.levels.clone();
    assert_eq!(saved, Some(vec!["store".to_owned()]));
    toggle(&tab, "regional", cx);
    let shown: Vec<String> = groups(&tab, cx)
        .into_iter()
        .flat_map(|(_, cards)| cards)
        .collect();
    let expected = [
        "Treasure Cup December 2026",
        "Store Tournament Vol. 4",
        "Treasure Cup August 2026",
    ];
    assert_eq!(shown, expected);
}

#[gpui::test]
fn test_order_and_levels_are_restored(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (first, cx) = tab(&world, cx);
    switch_order(&first, cx);
    toggle(&first, "*", cx);
    toggle(&first, "major", cx);
    let (again, cx) = tab(&world, cx);
    let told = told(&again, cx);
    assert_eq!(
        (&told["order"], &told["picked"]),
        (&json!("published"), &json!(["major"]))
    );
    let finals = titled("Recently published · 1", &["Finals Season 2"]);
    assert_eq!(groups(&again, cx), [finals]);
}

#[gpui::test]
fn test_no_level_picked_says_nothing_matches(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (tab, cx) = tab(&world, cx);
    assert_eq!(told(&tab, cx)["nothing"], Value::Null);
    toggle(&tab, "*", cx);
    assert_eq!(told(&tab, cx)["nothing"], "No events match.");
    world.data.returns(Ok(Vec::new()));
    read(&tab, cx);
    assert_eq!(told(&tab, cx)["nothing"], "No events yet.");
}

#[gpui::test]
fn test_a_card_shows_new_and_changed_only_while_they_are_recent(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (tab, cx) = tab(&world, cx);
    assert_eq!(
        badges(&tab, "Store Tournament Vol. 4", cx),
        ["NEW", "Tournament"]
    );
    world.clock.advance((24 * 30).hours()); // long past the "recent" window: neither badge any more
    assert_eq!(badges(&tab, "Store Tournament Vol. 4", cx), ["Tournament"]);
}

#[gpui::test]
fn test_a_card_shows_changed_after_a_page_changed(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (tab, cx) = tab(&world, cx);
    world.clock.advance(24.hours());
    let mut pages = six();
    pages[0].page = EventPage {
        period: "October 1 – 15, 2026".to_owned(),
        ..pages[0].page.clone()
    };
    pages[0].last_changed_at = Some(pages[0].first_seen + 24.hours());
    world.data.returns(Ok(pages));
    read(&tab, cx);
    let shown = badges(&tab, "Store Tournament Vol. 4", cx);
    assert_eq!(shown, ["NEW", "CHANGED", "Tournament"]);
}

#[gpui::test]
fn test_events_view_cards_and_search(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(six()), cx);
    let shown = |cx: &mut VisualTestContext| {
        let cards = groups(&tab, cx).into_iter().flat_map(|(_, cards)| cards);
        cards.collect::<Vec<_>>()
    };
    assert_eq!(shown(cx).len(), 6);
    search(&tab, " FINALS", cx);
    assert_eq!(shown(cx), ["Finals Season 2"]);
}

#[gpui::test]
fn test_events_filters_are_saved_and_restored(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (first, cx) = tab(&world, cx);
    search(&first, "cup", cx);
    let saved = || world.settings.current().view.events.clone();
    assert_eq!(saved().query, "", "not at every letter");
    leave_search(&first, InputEvent::Submitted, cx);
    assert_eq!(saved().query, "cup");
    search(&first, "finals", cx);
    leave_search(&first, InputEvent::Left, cx);
    assert_eq!(saved().query, "finals");
    first.update(cx, |tab, cx| {
        tab.change(|list| list.show_removed = true, cx)
    });
    let (again, cx) = tab(&world, cx);
    let told = told(&again, cx);
    assert_eq!(
        (&told["query"], &told["removed"]),
        (&json!("finals"), &json!(true))
    );
    assert_eq!(
        groups(&again, cx),
        [titled("Coming up · 1", &["Finals Season 2"])]
    );
}

#[gpui::test]
fn unit_what_is_typed_is_remembered_when_the_window_goes(cx: &mut TestAppContext) {
    let (tab, cx) = tab(&World::new(six()), cx);
    search(&tab, "cup", cx);
    let mut view = bounty_board_settings::ViewState::default();
    tab.read_with(cx, |tab, _| tab.save_into(&mut view));
    assert_eq!(view.events.query, "cup");
    assert_eq!(view.tab, bounty_board_settings::ViewState::default().tab);
}

#[gpui::test]
fn unit_a_filter_that_cannot_be_saved_is_taken_back_and_says_why(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (tab, cx) = tab(&world, cx);
    *world.settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    let before = told(&tab, cx);
    toggle(&tab, "*", cx);
    switch_order(&tab, cx);
    assert_eq!(told(&tab, cx), before);
    let said = cx.update(|_, cx| {
        let messages = messages(cx).read(cx);
        messages
            .texts()
            .iter()
            .any(|(_, text)| text.starts_with("Could not save the setting:"))
    });
    assert!(said);
}

#[gpui::test]
fn unit_a_failed_read_is_told_and_leaves_the_cards(cx: &mut TestAppContext) {
    let world = World::new(six());
    let (tab, cx) = tab(&world, cx);
    let before = groups(&tab, cx);
    world
        .data
        .returns(Err(StoreError::Failed("disk I/O error".to_owned())));
    let ((), log) = logs(|| read(&tab, cx));
    assert!(
        log.contains("reading the events failed: the database failed: disk I/O error"),
        "{log}"
    );
    assert_eq!(groups(&tab, cx), before);
    let told = cx.update(|_, cx| messages(cx).read(cx).texts().len());
    assert_eq!(told, 1);
}
