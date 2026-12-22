/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:18:54.522229
+ Revised: 	2026/12/21 22:15:29.377546
*/

//! The pictures of the app in `docs/screenshots` (the README's and the user guide's), taken of the demo world at 100 %
//! scale as the baselines are, and written over the old ones. Run by hand after a change of look, alone, with
//! `BOUNTY_BOARD_WRITE_SCREENSHOTS=1` (an `--ignored` run without it writes nothing), then look at every picture before
//! keeping it. The Map's picture stays the one taken with real tiles: the demo's are made up,
//! and a run that fetched the real ones would reach Esri.

use super::on_tab;
use bounty_board_ui_shared::harness::{App, Appearance, Notches, Show, State};
use std::path::Path;

/// Turn the wheel down over `area` until the top of `card` is at the top of it: one more notch would cut the card.
fn to_the_top(app: &App, area: &str, card: &str) {
    let top_of = |state: &State| state.whole(card).map(|place| place.top);
    let state = app.state();
    let page = state.visible(area).expect("the page is on screen").top;
    let mut top = top_of(&state).unwrap_or_else(|| panic!("no {card}: {state:?}"));
    // How far a notch moves the page, unknown until one is turned.
    let mut notch = 0.0;
    for _ in 0..60 {
        if top - page < notch {
            return;
        }
        app.wheel(area, Notches::Down(1));
        let now = app.wait_for("the page scrolled", |now| top_of(now) != Some(top));
        let next = top_of(&now).expect("the card is still there");
        (notch, top) = (top - next, next);
    }
    panic!("{card} never came to the top of {area}");
}

fn take(app: &App, appearance: Appearance, file: &str) {
    app.show(Show {
        appearance: Some(appearance),
        width: Some(1180.0),
        language: Some("en"),
        ..Show::default()
    });
    app.hover_at((1174.0, 6.0));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/screenshots");
    app.picture()
        .save(folder.join(file))
        .expect("the picture saved");
}

#[test]
#[ignore = "writes docs/screenshots: run by hand, alone, and look at every picture"]
fn docs_screenshots_of_the_demo() {
    if std::env::var("BOUNTY_BOARD_WRITE_SCREENSHOTS").as_deref() != Ok("1") {
        eprintln!("skipped: set BOUNTY_BOARD_WRITE_SCREENSHOTS=1 to write over docs/screenshots");
        return;
    }
    let app = on_tab("regionals");
    take(&app, Appearance::Dark, "regionals-dark.png");
    take(&app, Appearance::Light, "regionals-light.png");
    app.close();
    let app = on_tab("players");
    take(&app, Appearance::Dark, "players.png");
    app.close();
    let app = on_tab("settings");
    to_the_top(&app, "settings", "settings-licence");
    take(&app, Appearance::Dark, "settings-themes.png");
    app.close();
}
