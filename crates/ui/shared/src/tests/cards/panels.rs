/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:33.630372
+ Revised: 	2026/12/20 15:29:33.630372
*/

//! The panels a tournament's card and the Map panel share: what opens and closes them, and marking a player as going,
//! which reads the tournaments again.

use super::{
    shown::{alone, has_part, press_part},
    tournaments::{ANA, CUP, Tournaments},
};
use crate::{
    messages::Kind,
    tests::{told, until},
    tournament::{ImageOf, PanelsChange, TournamentPanels},
};
use bounty_board_core::{log_capture::logs_at, pictures::ImageSource, stop::StopSignal};
use bounty_board_players::Going;
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::{collections::BTreeSet, sync::Arc};
use tracing::Level;

/// A window on the tournament, with the panels of `prizes` and `players` open.
fn shown<'a>(
    prizes: &[i64],
    players: &[i64],
    cx: &'a mut TestAppContext,
) -> (Entity<Tournaments>, &'a mut VisualTestContext) {
    let catalog = Arc::new(FakeBrowserCatalog::default());
    let browsers = Browsers::new(catalog, Arc::new(FakeSettings::default()));
    let browsers = Arc::new(browsers);
    let image: ImageOf = Arc::new(|url: &str| ImageSource::Url(url.to_owned()));
    alone(cx, |_, cx| {
        Tournaments::new((prizes, players), &browsers, &image, cx)
    })
}

/// What the panels say, and what the tab heard of them.
fn panels<T>(
    tab: &Entity<Tournaments>,
    cx: &VisualTestContext,
    read: impl FnOnce(&TournamentPanels) -> T,
) -> (T, Vec<PanelsChange>) {
    tab.read_with(cx, |tab, cx| (read(tab.panels.read(cx)), tab.heard.clone()))
}

/// Marks Ana as going to the cup, or not.
fn mark(tab: &Entity<Tournaments>, going: Going, cx: &mut VisualTestContext) {
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.set_going((CUP, ANA), going, cx));
}

/// Every write waits for what is returned to be set.
fn hold(tab: &Entity<Tournaments>, cx: &VisualTestContext) -> StopSignal {
    let go = StopSignal::new();
    tab.read_with(cx, |tab, _| {
        *tab.register.hold.lock().expect("the hold") = Some(go.clone());
    });
    go
}

/// Waits until the tab is told to read the tournaments again.
fn read_again(tab: &Entity<Tournaments>, cx: &mut VisualTestContext) {
    let tab = tab.clone();
    until(cx, "the write", move |cx| {
        tab.read_with(cx, |tab, _| tab.heard.contains(&PanelsChange::Reread))
    });
}

fn asked(tab: &Entity<Tournaments>, cx: &VisualTestContext) -> Vec<(i64, i64, Going)> {
    tab.read_with(cx, |tab, _| {
        tab.register.asked.lock().expect("the writes").clone()
    })
}

#[gpui::test]
fn test_the_prize_table_opens_and_closes_and_says_so(cx: &mut TestAppContext) {
    let (tab, cx) = shown(&[], &[], cx);
    assert!(!panels(&tab, cx, |p| p.prizes_open(CUP)).0);
    press_part("tournament-7-prizes", cx);
    let (open, _) = panels(&tab, cx, |p| p.open_prizes().clone());
    assert_eq!(open, BTreeSet::from([CUP]));
    assert!(has_part("tournament-7-prize-table", cx));
    press_part("tournament-7-prizes", cx);
    assert!(!has_part("tournament-7-prize-table", cx));
    let (open, heard) = panels(&tab, cx, |p| p.prizes_open(CUP));
    assert!(!open);
    assert_eq!(heard, [PanelsChange::Opened; 2]);
}

#[gpui::test]
fn test_the_players_strip_opens_and_closes_and_says_so(cx: &mut TestAppContext) {
    let (tab, cx) = shown(&[], &[CUP], cx);
    assert!(has_part("tournament-7-player-strip", cx));
    press_part("tournament-7-going", cx);
    assert!(!has_part("tournament-7-player-strip", cx));
    let entity = tab.read_with(cx, |tab, _| tab.panels.clone());
    entity.update(cx, |panels, cx| panels.show_players(4, cx)); // as Register does
    let (open, heard) = panels(&tab, cx, |p| p.open_players().clone());
    assert_eq!(open, BTreeSet::from([4]));
    assert_eq!(heard, [PanelsChange::Opened; 2]);
}

#[gpui::test]
fn test_the_strip_closes_through_its_own_close_button(cx: &mut TestAppContext) {
    let (tab, cx) = shown(&[], &[CUP], cx);
    press_part("strip-7-close", cx);
    let (open, heard) = panels(&tab, cx, |p| p.players_open(CUP));
    assert!(!open);
    assert_eq!(heard, [PanelsChange::Opened]);
}

#[gpui::test]
fn test_marking_a_player_as_going_saves_it_and_rereads_the_tournaments(cx: &mut TestAppContext) {
    let (tab, cx) = shown(&[], &[CUP], cx);
    assert!(!has_part("tournament-7-going-line", cx));
    let go = hold(&tab, cx);
    press_part("strip-7-3-going", cx);
    let at_once = "the chip shows the choice at once, while it is written";
    let going = panels(&tab, cx, |p| p.going(CUP, &BTreeSet::new())).0;
    assert_eq!(going, BTreeSet::from([ANA]), "{at_once}");
    assert!(has_part("tournament-7-going-line", cx), "{at_once}");
    go.set();
    read_again(&tab, cx);
    assert_eq!(asked(&tab, cx), [(CUP, ANA, Going::Yes)]);
    assert!(has_part("tournament-7-going-line", cx), "as read again");
    press_part("strip-7-3-going", cx);
    until(cx, "the second write", |cx| {
        tab.read_with(cx, |tab, _| tab.heard.len() == 2)
    });
    assert_eq!(asked(&tab, cx)[1], (CUP, ANA, Going::No));
    assert!(!has_part("tournament-7-going-line", cx));
}

/// While the write runs the chip shows the choice; a second click on it sends nothing (the write is not done).
#[gpui::test]
fn test_a_going_choice_shows_before_it_is_saved_and_is_not_sent_twice(cx: &mut TestAppContext) {
    let (tab, cx) = shown(&[], &[], cx);
    let go = hold(&tab, cx);
    mark(&tab, Going::No, cx);
    let saved = BTreeSet::from([ANA]);
    assert!(panels(&tab, cx, |p| p.going(CUP, &saved)).0.is_empty());
    let elsewhere = panels(&tab, cx, |p| p.going(8, &saved)).0;
    assert_eq!(elsewhere, saved, "only at that tournament");
    mark(&tab, Going::Yes, cx); // already writing that player: left to finish
    go.set();
    read_again(&tab, cx);
    assert_eq!(asked(&tab, cx), [(CUP, ANA, Going::No)]);
}

#[gpui::test]
fn test_a_failed_going_write_is_told_and_the_tournaments_are_read_again(cx: &mut TestAppContext) {
    let (tab, cx) = shown(&[], &[], cx);
    tab.read_with(cx, |tab, _| {
        *tab.register.broken.lock().expect("the switch") = true;
    });
    let ((), log) = logs_at(Level::ERROR, || {
        mark(&tab, Going::Yes, cx);
        read_again(&tab, cx);
    });
    let (going, heard) = panels(&tab, cx, |p| p.going(CUP, &BTreeSet::new()));
    assert!(going.is_empty());
    assert_eq!(heard, [PanelsChange::Reread]);
    assert!(log.contains("database is locked"), "{log}");
    let told = told(cx);
    assert!(matches!(told.as_slice(), [(Kind::Failure, _)]), "{told:?}");
}

#[gpui::test]
fn test_a_prize_panel_with_every_picture_claimed_has_no_more_pictures_section(
    cx: &mut TestAppContext,
) {
    let (tab, cx) = shown(&[CUP], &[], cx);
    assert!(has_part("prizes-7-more-0-picture-0", cx));
    tab.update(cx, |tab, cx| {
        tab.cup.prize_pictures.truncate(1);
        cx.notify();
    });
    assert!(has_part("prizes-7-1-0-picture-0", cx), "the champion's");
    assert!(!has_part("prizes-7-more-0-picture-0", cx));
}

/// A prize's pictures grow above its thumbnails; two tournaments with the same prize don't open each other's.
#[gpui::test]
fn unit_a_prize_picture_grows_in_place_and_closes(cx: &mut TestAppContext) {
    let (_, cx) = shown(&[CUP], &[], cx);
    press_part("prizes-7-1-0-picture-1", cx);
    assert!(has_part("prizes-7-1-0-stage-picture", cx));
    press_part("prizes-7-1-0-stage-next", cx);
    press_part("prizes-7-1-0-stage-picture", cx);
    assert!(!has_part("prizes-7-1-0-stage-picture", cx));
}

/// One click copies a detail and says which.
#[gpui::test]
fn unit_a_player_s_detail_is_copied_with_a_click(cx: &mut TestAppContext) {
    let (_, cx) = shown(&[], &[CUP], cx);
    press_part("strip-7-3-0", cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Ana Lago"));
    assert_eq!(told(cx), [(Kind::Done, "Full name copied".to_owned())]);
}
