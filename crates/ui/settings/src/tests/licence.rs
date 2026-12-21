/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:54.443027
+ Revised: 	2026/12/20 15:58:54.443027
*/

//! The licence's section (`test_licence_view.py`).

use super::{made_up::World, shown::show};
use bounty_board_core::Clock;
use bounty_board_licence::{
    LicenceKind, LicenceStatus, Tone,
    testing::{CANONICAL, FakeLicenceRecord, KEY},
    words::words,
};
use gpui::TestAppContext;
use jiff::{ToSpan, tz::TimeZone};

/// What the section says: the headline, then the line under it.
fn says(world: World, cx: &mut TestAppContext) -> (String, Option<String>) {
    let told = show(world, cx).told()["licence"].clone();
    let text = |at: usize| told[at].as_str().map(str::to_owned);
    (text(0).expect("a headline"), text(1))
}

fn date(world: &World, days: i64) -> String {
    let moment = world.clock.now() + (days * 24).hours();
    let moment = TimeZone::system().to_datetime(moment);
    bounty_board_i18n::format_date(moment, "date").expect("a date")
}

fn activated() -> World {
    bounty_board_i18n::choose("en");
    let world = World::new();
    world.licence.activate(KEY).expect("activates");
    world
}

#[gpui::test]
fn test_settings_show_a_permanent_licence_and_how_long_it_runs_offline(cx: &mut TestAppContext) {
    let world = activated();
    let until = date(&world, 30);
    let (headline, offline) = says(world, cx);
    assert_eq!(headline, "Active · permanent");
    let offline = offline.expect("how long it works offline");
    let said = format!("Works without internet until {until}");
    assert!(offline.starts_with(&said), "{offline}");
}

#[gpui::test]
fn test_settings_show_a_test_licence_until_its_date(cx: &mut TestAppContext) {
    bounty_board_i18n::choose("en");
    let world = World::new();
    let record = FakeLicenceRecord {
        test: true,
        expires_at: Some(world.clock.now() + (60 * 24).hours()),
        ..FakeLicenceRecord::default()
    };
    world.licences.server.set_licence(CANONICAL, record);
    world.licence.activate(KEY).expect("activates");
    let ends = date(&world, 60);
    assert_eq!(says(world, cx).0, format!("Test licence · ends on {ends}"));
}

#[gpui::test]
fn test_settings_warn_when_the_offline_days_are_running_out(cx: &mut TestAppContext) {
    let world = activated();
    world.licences.server.go_down();
    world.clock.advance((26 * 24).hours());
    let mut shown = show(world, cx);
    let standing = shown
        .tab
        .read_with(shown.cx, |tab, _| tab.licence.standing());
    let (warning, tone) = standing.offline.expect("how long it works offline");
    assert!(warning.starts_with("Connect to the internet"), "{warning}");
    assert_eq!(tone, Tone::Problem);
    shown.told();
}

#[gpui::test]
fn test_settings_say_when_the_licence_doesnt_hold(cx: &mut TestAppContext) {
    let world = activated();
    world.clock.advance((31 * 24).hours());
    let needs_check = words().status_text(&LicenceStatus::of(LicenceKind::NeedsCheck));
    assert_eq!(says(world, cx), (needs_check, None));
}

/// Where the licence stands is asked again each time the tab is opened.
#[gpui::test]
fn unit_opening_the_tab_again_says_where_the_licence_stands_now(cx: &mut TestAppContext) {
    let mut shown = show(activated(), cx);
    shown.world.clock.advance((31 * 24).hours());
    shown.again();
    let told = shown.told();
    let headline = told["licence"][0].as_str().unwrap_or_default();
    assert!(
        headline.starts_with("Bounty Board needs to confirm"),
        "{headline}"
    );
}
