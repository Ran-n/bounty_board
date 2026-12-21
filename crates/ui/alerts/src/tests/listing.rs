/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.999605
+ Revised: 	2026/12/21 01:46:38.999605
*/

//! What the tab lists and opens: the ported cases of `tests/ui/test_alerts_view.py`, and the Alerts cases of
//! `test_delivery_labels.py`, `test_remembered_open_state.py`, `test_stores.py` and `test_views.py`.

use super::made_up::{World, booster, seeded};
use super::opened::{entry, settle, shown, tab, toggle, told};
use crate::draw::icon_of;
use bounty_board_alerts::{
    AlertKind, Delivery, NotificationRecord,
    log_view::{OpenAlerts, PLAIN_LOOK},
};
use bounty_board_settings::{LoadProblem, SettingsRepository, ViewState};
use bounty_board_ui_shared::{Icon, tab::Tab};
use gpui::TestAppContext;
use serde_json::{Value, json};

#[test]
fn test_every_alert_kind_but_the_summary_and_the_test_has_its_own_icon() {
    let plain = icon_of(PLAIN_LOOK.mark);
    let own: Vec<AlertKind> = AlertKind::ALL
        .into_iter()
        .filter(|kind| kind.look().is_some_and(|look| icon_of(look.mark) != plain))
        .collect();
    let left: Vec<AlertKind> = AlertKind::ALL
        .into_iter()
        .filter(|kind| !own.contains(kind))
        .collect();
    assert_eq!(left, [AlertKind::Summary, AlertKind::Test]);
}
#[test]
fn test_every_store_alert_kind_has_an_icon() {
    let store_kinds: Vec<AlertKind> = AlertKind::ALL
        .into_iter()
        .filter(|kind| kind.value().contains("store"))
        .collect();
    assert_eq!(store_kinds.len(), 6);
    assert!(store_kinds.iter().all(|kind| kind.look().is_some()));
}

#[gpui::test]
fn test_an_opened_alert_without_a_link_has_no_button(cx: &mut TestAppContext) {
    let world = World::new(vec![NotificationRecord {
        link: String::new(),
        ..booster()
    }]);
    let (tab, _, cx) = tab(&world, cx);
    toggle(&tab, 1, cx);
    let opened = entry(&tab, 0, cx);
    assert_eq!(
        (&opened["body"], &opened["link"]),
        (&json!("A new booster."), &Value::Null)
    );
    toggle(&tab, 1, cx); // and closes again
    assert_eq!(entry(&tab, 0, cx)["body"], Value::Null);
}

#[gpui::test]
fn test_an_alert_kind_from_a_newer_version_gets_the_plain_icon(cx: &mut TestAppContext) {
    let world = World::new(vec![NotificationRecord {
        kind: "from_the_future".to_owned(),
        ..booster()
    }]);
    let (tab, _, cx) = tab(&world, cx);
    let shown = entry(&tab, 0, cx);
    assert_eq!(shown["icon"], format!("{:?}", Icon::NotificationsOutlined));
    assert_eq!(shown["role"], Value::Null);
}

#[gpui::test]
fn test_failed_delivery_chip_says_why(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(vec![booster()]), cx);
    let shown = entry(&tab, 0, cx);
    assert_eq!(shown["chips"], json!(["Telegram ✗"]));
    assert!(
        shown["hints"][0]
            .as_str()
            .is_some_and(|hint| hint.contains("timed out"))
    );
    assert_eq!(shown["icon"], format!("{:?}", Icon::NewReleasesOutlined));
}

#[gpui::test]
fn regression_the_alerts_chip_shows_the_players_name_again(cx: &mut TestAppContext) {
    let world = World::new(vec![NotificationRecord {
        deliveries: vec![Delivery::sent("email → #3")],
        ..booster()
    }]);
    world.data.names(&[(3, "ana")]);
    let (tab, _, cx) = tab(&world, cx);
    assert_eq!(entry(&tab, 0, cx)["chips"], json!(["Email → ana ✓"]));
}

#[gpui::test]
fn test_the_alerts_chip_of_a_deleted_player(cx: &mut TestAppContext) {
    let world = World::new(vec![NotificationRecord {
        deliveries: vec![Delivery::sent("email → #77")],
        ..booster()
    }]);
    let (tab, _, cx) = tab(&world, cx);
    assert_eq!(entry(&tab, 0, cx)["chips"], json!(["Email → player #77 ✓"]));
}

/// The two alerts of `test_remembered_open_state.py`, saved before the names were left out of the log.
fn alert_log() -> Vec<NotificationRecord> {
    let one = NotificationRecord {
        link: String::new(),
        deliveries: vec![Delivery::failed("email → ana #3", "timed out")],
        ..booster()
    };
    vec![one.clone(), NotificationRecord { id: 2, ..one }]
}

#[gpui::test]
fn regression_expanded_alerts_are_remembered_and_dropped_once_gone(cx: &mut TestAppContext) {
    let world = World::new(alert_log());
    let (first, _, cx) = tab(&world, cx);
    toggle(&first, 2, cx);
    assert_eq!(world.settings.current().view.alerts.open, [2]);
    let (again, _, cx) = tab(&world, cx);
    let open = again.read_with(cx, |tab, _| tab.open.clone());
    assert_eq!(open, OpenAlerts::new(&[2]));
    world.data.returns(alert_log()[..1].to_vec()); // alert 2 pruned from the log
    again.update(cx, |tab, cx| tab.refresh(cx));
    settle(&again, cx);
    let mut view = ViewState::default();
    again.read_with(cx, |tab, _| tab.save_into(&mut view));
    assert!(view.alerts.open.is_empty());
}

#[gpui::test]
fn test_a_delivery_to_a_player_shows_the_channel_in_words(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(alert_log()), cx);
    assert_eq!(entry(&tab, 0, cx)["chips"], json!(["Email → ana #3 ✗"]));
}

#[gpui::test]
fn test_alerts_entry_expands_in_place(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(seeded()), cx);
    toggle(&tab, 2, cx);
    let body = entry(&tab, 0, cx)["body"].take();
    assert!(
        body.as_str()
            .is_some_and(|body| body.contains("Upcoming tournaments")),
        "{body}"
    );
}

#[gpui::test]
fn unit_an_entry_that_cannot_be_saved_open_stays_closed_and_says_why(cx: &mut TestAppContext) {
    let world = World::new(seeded());
    let (tab, _, cx) = tab(&world, cx);
    *world.settings.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    toggle(&tab, 2, cx);
    assert_eq!(entry(&tab, 0, cx)["open"], false);
    assert!(
        shown(cx)
            .iter()
            .any(|text| text.starts_with("Could not save the setting:"))
    );
}

#[gpui::test]
fn unit_an_empty_log_says_so_and_has_nothing_to_mark(cx: &mut TestAppContext) {
    let (tab, _, cx) = tab(&World::new(Vec::new()), cx);
    let shown = told(&tab, cx);
    assert_eq!(shown["nothing"], "No alerts yet.");
    assert_eq!(shown["mark_read"], false);
}
