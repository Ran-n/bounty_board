/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:00.685282
+ Revised: 	2026/12/22 20:18:06.421931
*/

//! The tab as it is drawn, and as it answers posted clicks and keys (`test_views.py`, `test_updates_view.py`,
//! `tests/desktop/test_settings.py`).

mod followed;
mod licences;
mod reached;
mod running;
mod updates;

use super::pages::Found;
use bounty_board_ui_shared::harness::{App, Appearance, State};

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;
const HEIGHT: f32 = 820.0;
/// Dark and light, at the usual width and the least one, and in the language with the longest words at the least.
const LOOKS: [(&str, Appearance, f32, &str); 5] = [
    ("dark", Appearance::Dark, WIDE, "en"),
    ("light", Appearance::Light, WIDE, "en"),
    ("narrow_dark", Appearance::Dark, NARROW, "en"),
    ("narrow_light", Appearance::Light, NARROW, "en"),
    ("narrow_spanish", Appearance::Dark, NARROW, "es"),
];
/// Where the page begins, under the header.
const TOP: f64 = 62.0;

/// A section, by its name, and its place among them.
#[derive(Clone, Copy, Debug)]
struct Section(&'static str, usize);

const HOME: Section = Section("settings-home", 0);
const FOLLOWING: Section = Section("settings-following", 1);
const STORES: Section = Section("settings-stores", 2);
const ALERTS: Section = Section("settings-alerts", 3);
const CHANNELS: Section = Section("settings-channels", 4);
const LICENCE: Section = Section("settings-licence", 5);
const APPEARANCE: Section = Section("settings-appearance", 6);
const SYSTEM: Section = Section("settings-system", 7);
const UPDATES: Section = Section("settings-updates", 8);
const ABOUT: Section = Section("settings-about", 9);
const ALL: [Section; 10] = [
    HOME, FOLLOWING, STORES, ALERTS, CHANNELS, LICENCE, APPEARANCE, SYSTEM, UPDATES, ABOUT,
];

/// The section is at the top of the page, or the page is at its end.
fn is_at_top(state: &State, section: Section) -> bool {
    let top = state.whole(section.0).map(|place| place.top);
    let end = state.whole(ABOUT.0).map(|last| last.top + last.height);
    let page_ends = state.size()[1] - 16.0;
    top.is_some_and(|top| (top - TOP).abs() < 1.0) || end.is_some_and(|end| end <= page_ends)
}

/// Bring `section` to the top, as far as the page goes; the first one with the warning over it, when there is one.
fn bring(app: &App, section: Section) -> State {
    let over = if app.state().whole("settings-warning").is_some() {
        1
    } else {
        0
    };
    if section.1 == 0 {
        app.shortcut("ctrl-0");
        let first = ["settings-warning", HOME.0][1 - over];
        return app.wait_for(first, |state| {
            let place = state.whole(first);
            place.is_some_and(|place| (place.top - TOP).abs() < 1.0)
        });
    }
    app.shortcut(&format!("ctrl-{}", section.1 + over));
    app.wait_for(section.0, |state| is_at_top(state, section))
}

/// Every look, with `section` at the top.
fn assert_every_look(app: &App, state: &str, section: Option<Section>) {
    for (look, appearance, width, language) in LOOKS {
        app.resize(width, HEIGHT);
        app.look("gruvbox", appearance, language);
        if let Some(section) = section {
            bring(app, section);
        }
        app.hover_at((f64::from(width) - 6.0, 6.0));
        let name = format!("settings_{state}_{look}");
        app.assert_looks(env!("CARGO_MANIFEST_DIR"), &name);
    }
    app.resize(WIDE, HEIGHT);
    app.look("gruvbox", Appearance::Dark, "en");
}

/// The sections from the top down.
fn drawn_order(state: &State) -> Vec<&'static str> {
    let mut drawn: Vec<(f64, &str)> = ALL
        .iter()
        .filter_map(|section| Some((state.whole(section.0)?.top, section.0)))
        .collect();
    drawn.sort_by(|one, other| one.0.total_cmp(&other.0));
    drawn.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn rendered_settings_sections_run_from_where_and_what_to_alerts_to_the_app() {
    let app = Found::Used.open();
    assert_eq!(drawn_order(&app.state()), ALL.map(|section| section.0));
    app.close();
}

/// About, which the Python window didn't have, is the last one.
#[test]
fn rendered_settings_lists_updates_right_after_system() {
    let app = Found::New.open();
    let order = drawn_order(&app.state());
    assert_eq!(order[7..], [SYSTEM.0, UPDATES.0, ABOUT.0]);
    app.close();
}

/// Opened from the licence screen, Settings has what a locked copy needs: its licence, its looks, the app on this PC,
/// its updates and About; the notice of a new version still brings Updates to the top. A copy never activated has no
/// licence to confirm, so its Licence section offers no Check now.
#[test]
fn rendered_settings_on_the_licence_screen_keep_to_what_a_locked_copy_needs() {
    let app = Found::OnLicenceScreen.open();
    let state = app.state();
    assert_eq!(state.page()["on_licence_screen"], true);
    let expected = [LICENCE.0, APPEARANCE.0, SYSTEM.0, UPDATES.0, ABOUT.0];
    assert_eq!(drawn_order(&state), expected);
    assert_eq!(state.page()["licence_checkable"], false);
    assert!(state.visible("licence-check").is_none(), "no Check now");
    app.resize(NARROW, 520.0);
    app.shortcut("ctrl-u");
    let state = app.wait_for("the updates", |state| {
        state
            .whole(UPDATES.0)
            .is_some_and(|place| (place.top - TOP).abs() < 1.0)
    });
    assert!(state.visible("updates-primary").is_some());
    app.close();
}
