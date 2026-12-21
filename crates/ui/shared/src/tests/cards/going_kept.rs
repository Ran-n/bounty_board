/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 04:18:09.277448
+ Revised: 	2026/12/21 04:18:34.244842
*/

//! When a written going choice stops counting: once the write is done, or, for a tab that says when it shows the
//! tournaments read again (`kept_until_read_again`), only then, so a card never shows the old choice in between.

use super::tournaments::{ANA, CUP, Register};
use crate::{
    messages::Kind,
    tests::{told, until},
    tournament::{ImageOf, PanelServices, PanelsChange, TournamentPanels},
};
use bounty_board_core::{log_capture::logs, pictures::ImageSource};
use bounty_board_players::Going;
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use gpui::{AppContext, Entity, TestAppContext};
use std::{cell::Cell, collections::BTreeSet, convert::identity, rc::Rc, sync::Arc};

/// Panels on `register`, made as `made` says, and how many times they asked for a reread.
fn panels(
    register: &Arc<Register>,
    made: fn(TournamentPanels) -> TournamentPanels,
    cx: &mut TestAppContext,
) -> (Entity<TournamentPanels>, Rc<Cell<usize>>) {
    bounty_board_i18n::choose("en");
    let catalog = Arc::new(FakeBrowserCatalog::default());
    let browsers = Arc::new(Browsers::new(catalog, Arc::new(FakeSettings::default())));
    let image: ImageOf = Arc::new(|url: &str| ImageSource::Url(url.to_owned()));
    let services = PanelServices {
        going: Arc::clone(register) as _,
        image,
        browsers,
    };
    let rereads = Rc::new(Cell::new(0));
    let heard = Rc::clone(&rereads);
    let panels = cx.update(|cx| {
        let panels = TournamentPanels::new(services, [], []);
        let panels = cx.new(|_| made(panels));
        cx.subscribe(&panels, move |_, change: &PanelsChange, _| {
            if *change == PanelsChange::Reread {
                heard.set(heard.get() + 1);
            }
        })
        .detach();
        panels
    });
    (panels, rereads)
}

/// Marks Ana as going to the cup and waits until the write is done and a reread asked for.
fn mark_and_write(
    (panels, rereads): &(Entity<TournamentPanels>, Rc<Cell<usize>>),
    cx: &mut TestAppContext,
) {
    panels.update(cx, |panels, cx| {
        panels.set_going((CUP, ANA), Going::Yes, cx)
    });
    until(cx, "the write", |_| rereads.get() == 1);
}

fn going(panels: &Entity<TournamentPanels>, cx: &TestAppContext) -> BTreeSet<i64> {
    panels.read_with(cx, |panels, _| panels.going(CUP, &BTreeSet::new()))
}

#[gpui::test]
fn unit_a_kept_choice_counts_once_written_until_the_tournaments_are_read_again(
    cx: &mut TestAppContext,
) {
    let register = Arc::<Register>::default();
    let shown = panels(&register, TournamentPanels::kept_until_read_again, cx);
    mark_and_write(&shown, cx);
    let ana = BTreeSet::from([ANA]);
    assert_eq!(going(&shown.0, cx), ana, "written, not read again yet");
    shown.0.update(cx, |panels, _| panels.read_again());
    assert!(going(&shown.0, cx).is_empty(), "what is read is shown now");
}

#[gpui::test]
fn unit_a_choice_stops_counting_once_written_when_nobody_says_it_was_read_again(
    cx: &mut TestAppContext,
) {
    let register = Arc::<Register>::default();
    let shown = panels(&register, identity, cx);
    mark_and_write(&shown, cx);
    assert!(going(&shown.0, cx).is_empty(), "the tab's own read decides");
}

#[gpui::test]
fn unit_a_kept_choice_that_failed_to_be_written_stops_counting_at_once(cx: &mut TestAppContext) {
    let register = Arc::<Register>::default();
    *register.broken.lock().expect("the switch") = true;
    let shown = panels(&register, TournamentPanels::kept_until_read_again, cx);
    let ((), log) = logs(|| mark_and_write(&shown, cx));
    assert!(going(&shown.0, cx).is_empty(), "never in the database");
    assert!(log.contains("database is locked"), "{log}");
    let told = told(cx);
    assert!(matches!(told.as_slice(), [(Kind::Failure, _)]), "{told:?}");
}
