/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:53:20.099986
+ Revised: 	2026/12/22 11:01:40.713777
*/

//! Desktop tests: the real executable on the demo world (`src/demo.rs`) in a scratch data folder, driven through
//! `bounty_board_ui_shared::harness` (posted input, its state asked, `PrintWindow`) and closed by each way out. The
//! window is cloaked (`--test-driver`): it never shows, never takes the keyboard; set
//! `BOUNTY_BOARD_SHOW_TEST_WINDOW=1` to watch. Each run has its own data folder, so runs side by side never meet.
//!
//! Each tab has a folder here for the tests of it in the whole window (its `mod.rs` is where they start, so a module
//! it adds lands in that folder too), and one of the same name under `tests/baselines` once it has a baseline. How to write one: docs/development.md, "A rendered test".

#![cfg(windows)]

use bounty_board_ui_shared::harness::{App, Appearance, Launch, Notches, Show, State};
use serde_json::Value;
use std::path::Path;

#[path = "desktop/alone.rs"]
mod alone;
#[path = "desktop/data.rs"]
mod data;
#[path = "desktop/handover.rs"]
mod handover;
#[path = "desktop/lifecycle.rs"]
mod lifecycle;
#[path = "desktop/person.rs"]
mod person;
#[path = "desktop/release.rs"]
mod release;
#[path = "desktop/screenshots.rs"]
mod screenshots;
#[path = "desktop/shell.rs"]
mod shell;
#[path = "desktop/shutdown_steps.rs"]
mod shutdown_steps;

/// The data folder the last 0.x left, and what a run of this app must make of it (shared with `tests/handover.rs`
/// and `tools/release`'s 0.19 tests).
#[path = "handover/check.rs"]
mod check;
#[path = "handover/logged.rs"]
mod logged;

#[path = "desktop/alerts/mod.rs"]
mod alerts;
#[path = "desktop/entries/mod.rs"]
mod entries;
#[path = "desktop/events/mod.rs"]
mod events;
#[path = "desktop/licence/mod.rs"]
mod licence;
#[path = "desktop/map/mod.rs"]
mod map;
#[path = "desktop/players/mod.rs"]
mod players;
#[path = "desktop/products/mod.rs"]
mod products;
#[path = "desktop/real/mod.rs"]
mod real;
#[path = "desktop/settings/mod.rs"]
mod settings;
#[path = "desktop/stores/mod.rs"]
mod stores;
#[path = "desktop/tournaments/mod.rs"]
mod tournaments;
#[path = "desktop/tray/mod.rs"]
mod tray;
#[path = "desktop/updates/mod.rs"]
mod updates;
#[path = "desktop/window/mod.rs"]
mod window;

/// The app as a driven window, drawn as the system's dark look asks, whatever look the PC is in: the baselines and the
/// theme tests were made in it, and a runner's Windows is light. A test of the other look asks for it again
/// (`--appearance light`; the last one given counts).
fn app() -> Launch {
    Launch::app(env!("CARGO_BIN_EXE_bounty-board"))
        .argument("--appearance")
        .argument("dark")
}

/// The app's window on the demo world, the tab `key` opened with a click.
fn on_tab(key: &str) -> App {
    let app = App::drawn(app());
    app.click(&format!("tab-{key}"));
    app.wait_for("the tab", |state| state.page()["tab"] == key);
    app
}

/// Scroll `area` down until `name` is whole in sight, a notch or two at a time, each waited for: where it stops is the
/// same in every run.
fn into_sight(app: &App, (area, name): (&str, &str)) -> State {
    let mut state = app.state();
    for _ in 0..60 {
        let seen = state.visible(name);
        if seen.is_some() && seen == state.whole(name) {
            return state;
        }
        let top = |state: &State| state.whole(name).map(|place| place.top);
        let before = top(&state);
        app.wheel(area, Notches::Down(2));
        state = app.wait_for("the page scrolled", |now| top(now) != before);
    }
    panic!("{name} never came into sight: {state:?}");
}

/// The settings file as it is now.
fn saved(home: &Path) -> Value {
    let text = std::fs::read_to_string(home.join("settings.json")).expect("the settings file");
    serde_json::from_str(&text).expect("settings")
}

/// Close it, keeping its folder, and start it there again, until it is drawn.
fn again(app: App) -> App {
    let home = app.close_and_keep();
    let app = App::start_in(home, self::app());
    app.wait_for("the window", |state| state.frame() > 0);
    app
}

/// The five looks of a state with words of its own: dark and light, wide and at the least width, and Spanish (the
/// longest words) at the least width. The pointer is out of the way; the window is left wide, dark and in English.
fn assert_every_look(app: &App, name: &str) {
    assert_every_look_at(app, name, |_| {});
}

/// [`assert_every_look`] of a part of a page: `bring` brings it into sight again after each change of the look.
fn assert_every_look_at(app: &App, name: &str, bring: impl Fn(&App)) {
    let looks = [
        ("dark", Appearance::Dark, 1180.0, "en"),
        ("light", Appearance::Light, 1180.0, "en"),
        ("narrow_dark", Appearance::Dark, 760.0, "en"),
        ("narrow_light", Appearance::Light, 760.0, "en"),
        ("narrow_spanish", Appearance::Dark, 760.0, "es"),
    ];
    for (look, appearance, width, language) in looks {
        app.show(Show {
            appearance: Some(appearance),
            width: Some(width),
            language: Some(language),
            ..Show::default()
        });
        bring(app);
        app.hover_at((f64::from(width) - 6.0, 6.0));
        app.assert_looks(env!("CARGO_MANIFEST_DIR"), &format!("{name}_{look}"));
    }
    app.show(Show {
        appearance: Some(Appearance::Dark),
        width: Some(1180.0),
        language: Some("en"),
        ..Show::default()
    });
}
