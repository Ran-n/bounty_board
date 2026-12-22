/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:23:12.806268
+ Revised: 	2026/12/22 18:23:12.806268
*/

//! Cancelling the download of a new version from beside its progress.

use super::installing::{packaged, press, primary, until_phase};
use super::section;
use crate::tests::{made_up::locked, shown::show};
use bounty_board_core::log_capture::logs_at;
use bounty_board_update::{InstallPhase, testing::Gate};
use gpui::TestAppContext;
use serde_json::{Value, json};
use tracing::Level;

/// Cancel stands beside the progress while the download runs, stops it, and Install is offered again, with no error.
#[gpui::test]
fn test_cancel_beside_the_progress_stops_the_download_and_offers_install_again(
    cx: &mut TestAppContext,
) {
    let world = packaged();
    let hold = Gate::default();
    *locked(&world.downloader.hold) = Some(hold.clone());
    *locked(&world.downloader.steps) = vec![500];
    let mut shown = show(world, cx);
    assert_eq!(
        section(&mut shown)["cancel"],
        false,
        "nothing to cancel yet"
    );
    press(&mut shown);
    let half = json!(["Downloading 99.0.0… 50%", "Wait"]);
    shown.until("half of it", |told| told["updates"]["primary"] == half);
    assert_eq!(section(&mut shown)["cancel"], true);
    let section_view = shown.tab.read_with(shown.cx, |tab, _| tab.updates.clone());
    let ((), log) = logs_at(Level::INFO, || {
        section_view.update(shown.cx, |updates, cx| updates.cancel(cx));
    });
    assert!(log.contains("the download of 99.0.0 is cancelled"), "{log}");
    hold.open();
    until_phase(&mut shown, InstallPhase::Idle);
    assert_eq!(primary(&mut shown), json!(["Install 99.0.0", "Install"]));
    assert_eq!(section(&mut shown)["cancel"], false);
    assert_eq!(section(&mut shown)["install"], Value::Null);
    assert!(shown.messages().is_empty(), "a cancel is no failure");
}

/// With nothing under way, Cancel does nothing and says nothing.
#[gpui::test]
fn unit_cancel_with_nothing_under_way_does_nothing(cx: &mut TestAppContext) {
    let mut shown = show(packaged(), cx);
    let updates = shown.updates.clone();
    assert!(!updates.read_with(shown.cx, |updates, _| updates.cancellable()));
    updates.update(shown.cx, crate::UpdateActions::cancel);
    assert_eq!(shown.world.installs.state().phase, InstallPhase::Idle);
    assert!(shown.messages().is_empty());
}
