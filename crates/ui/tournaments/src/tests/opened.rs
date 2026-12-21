/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.640038
+ Revised: 	2026/12/21 02:15:10.640038
*/

//! The tab in a window of gpui's own, on the fakes, and what the tests ask of it.

use super::made_up::World;
use crate::TournamentsTab;
use bounty_board_players::Going;
use bounty_board_ui_shared::{
    driver::Inspect,
    fields::InputEvent,
    messages::messages,
    tab::{Request, Tab},
};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

/// What the tab asked of the window, in order.
pub type Asked = Rc<RefCell<Vec<Request>>>;

/// The tab on `world` in a window, not read yet, in English; and what it asks of the window.
pub fn unread<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<TournamentsTab>, Asked, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    let services = world.services();
    let (tab, cx) = cx.add_window_view(|window, cx| TournamentsTab::new(services, window, cx));
    let asked: Asked = Rc::default();
    let heard = Rc::clone(&asked);
    cx.update(|_, cx| {
        cx.subscribe(&tab, move |_, request: &Request, _| {
            heard.borrow_mut().push(request.clone())
        })
        .detach();
    });
    (tab, asked, cx)
}

/// The same, its tournaments read.
pub fn tab<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<TournamentsTab>, Asked, &'a mut VisualTestContext) {
    let (tab, asked, cx) = unread(world, cx);
    read(&tab, cx);
    (tab, asked, cx)
}

/// Reads the tournaments again and waits until they are shown, or why not.
pub fn read(tab: &Entity<TournamentsTab>, cx: &mut VisualTestContext) {
    tab.update(cx, |tab, cx| tab.refresh(cx));
    settle(tab, cx, |_| true);
}

/// Waits until no read is under way and `done` says so.
pub fn settle(
    tab: &Entity<TournamentsTab>,
    cx: &mut VisualTestContext,
    done: impl Fn(&Value) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        let busy = tab.read_with(cx, |tab, _| tab.loader.busy());
        if !busy && done(&told(tab, cx)) {
            return;
        }
        assert!(Instant::now() < deadline, "the tab never finished its work");
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub fn told(tab: &Entity<TournamentsTab>, cx: &mut VisualTestContext) -> Value {
    cx.update(|window, cx| tab.read(cx).inspect(window, cx))
}

/// What the card of the tournament `id` tells, `null` while it isn't shown.
pub fn card(tab: &Entity<TournamentsTab>, id: i64, cx: &mut VisualTestContext) -> Value {
    told(tab, cx)["cards"][id.to_string()].take()
}

/// The cities of the cards shown, in order.
pub fn cities(tab: &Entity<TournamentsTab>, cx: &mut VisualTestContext) -> Vec<String> {
    let months = told(tab, cx)["months"].take();
    let months: Vec<(String, Vec<String>)> =
        serde_json::from_value(months).expect("titles, each with its cards'");
    months.into_iter().flat_map(|(_, cities)| cities).collect()
}

/// Types in the search box, as the user does.
pub fn search(tab: &Entity<TournamentsTab>, text: &str, cx: &mut VisualTestContext) {
    let field = tab.read_with(cx, |tab, _| tab.search.clone());
    field.update(cx, |field, cx| {
        field.set_text(text, cx);
        cx.emit(InputEvent::Changed);
    });
    cx.run_until_parked();
}

/// Leaves the search box, or presses Enter in it.
pub fn leave_search(tab: &Entity<TournamentsTab>, event: InputEvent, cx: &mut VisualTestContext) {
    let field = tab.read_with(cx, |tab, _| tab.search.clone());
    field.update(cx, |_, cx| cx.emit(event));
    cx.run_until_parked();
}

/// Opens or closes a card's prize table, as its button does.
pub fn toggle_prizes(tab: &Entity<TournamentsTab>, id: i64, cx: &mut VisualTestContext) {
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.toggle_prizes(id, cx));
    cx.run_until_parked();
}

/// Opens a card's players' strip, as "Who's going" and Register do, or closes it.
pub fn show_players(
    tab: &Entity<TournamentsTab>,
    (id, shown): (i64, bool),
    cx: &mut VisualTestContext,
) {
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| {
        if shown {
            panels.show_players(id, cx);
        } else {
            panels.hide_players(id, cx);
        }
    });
    cx.run_until_parked();
}

/// Marks the player as going to the tournament, or not, as the strip's chip does, and waits until it is read again.
pub fn set_going(
    tab: &Entity<TournamentsTab>,
    (id, player): (i64, i64),
    going: Going,
    cx: &mut VisualTestContext,
) {
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    let reads = tab.read_with(cx, |tab, _| {
        tab.views
            .iter()
            .find(|view| view.id == id)
            .map(|view| view.going.clone())
    });
    panels.update(cx, |panels, cx| panels.set_going((id, player), going, cx));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.run_until_parked();
        let now = tab.read_with(cx, |tab, _| {
            tab.views
                .iter()
                .find(|view| view.id == id)
                .map(|view| view.going.clone())
        });
        if now != reads && !tab.read_with(cx, |tab, _| tab.loader.busy()) {
            return;
        }
        assert!(Instant::now() < deadline, "the choice was never read again");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The messages on screen, the newest last.
pub fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let messages = messages(cx).read(cx);
        messages
            .texts()
            .into_iter()
            .map(|(_, text)| text.to_owned())
            .collect()
    })
}

/// Builds another tab on the same world, as the next start does, without reading.
pub fn restarted(world: &World, cx: &mut VisualTestContext) -> Entity<TournamentsTab> {
    let services = world.services();
    let (tab, _) = cx.update(|window, cx| {
        let tab = cx.new(|cx| TournamentsTab::new(services, window, cx));
        (tab, ())
    });
    tab
}
