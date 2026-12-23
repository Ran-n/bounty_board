/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:18:54.522229
+ Revised: 	2026/12/23 15:00:13.191535
*/

//! The pictures of the app in `docs/screenshots` (the README's), taken of the demo world at 100 % scale as the baselines
//! are, and written over the old ones: one SVG each, holding the light and the dark picture and showing the one of the
//! reader's own mode (GitLab and Codeberg drop `<picture>`). Run by hand after a change of look, alone, with
//! `BOUNTY_BOARD_WRITE_SCREENSHOTS=1` (an `--ignored` run without it writes nothing), then look at every picture before
//! keeping it. The demo's map tiles are made up, so the Map's picture has a run of its own,
//! [`docs_screenshot_of_the_map_with_real_tiles`]: the demo with the `real-tiles` twist, which fetches Esri's tiles
//! only through the proxy `ALL_PROXY` names (Tor: `socks5h://127.0.0.1:9050`).

use super::{app, on_tab};
use base64::{Engine, engine::general_purpose::STANDARD};
use bounty_board::demo::TWISTS_ENV;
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

/// `app` as it stands, light and dark, written to `docs/screenshots/<name>.svg`.
fn take(app: &App, name: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/screenshots");
    let light = shown(app, Appearance::Light);
    let dark = shown(app, Appearance::Dark);
    let (width, height) = (light.width, light.height);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><style>.dark{{display:none}}@media (prefers-color-scheme:dark){{.light{{display:none}}.dark{{display:inline}}}}</style><image class="light" width="{width}" height="{height}" href="data:image/png;base64,{}"/><image class="dark" width="{width}" height="{height}" href="data:image/png;base64,{}"/></svg>
"#,
        light.png, dark.png
    );
    std::fs::write(folder.join(format!("{name}.svg")), svg).expect("the picture saved");
}

/// A picture of the window: its size and its PNG in base64.
struct Taken {
    width: u32,
    height: u32,
    png: String,
}

fn shown(app: &App, appearance: Appearance) -> Taken {
    app.show(Show {
        appearance: Some(appearance),
        width: Some(1180.0),
        language: Some("en"),
        ..Show::default()
    });
    app.hover_at((1174.0, 6.0));
    if app.state().page()["tab"] == "map" {
        every_tile_drawn(app);
    }
    let picture = app.picture();
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let file = scratch.path().join("picture.png");
    picture.save(&file).expect("the picture saved");
    Taken {
        width: picture.width(),
        height: picture.height(),
        png: STANDARD.encode(std::fs::read(&file).expect("the picture read")),
    }
}

/// The map's tiles are each theme's own.
fn every_tile_drawn(app: &App) {
    app.wait_for("the pins and every tile in view, real ones", |state| {
        let shown = &state.page()["shown"];
        let tiles = &shown["tiles"];
        shown["loaded"] == true
            && tiles["pending"] == 0
            && tiles["failed"] == 0
            && tiles["drawn"] == tiles["in_view"]
    });
}

#[test]
#[ignore = "writes docs/screenshots: run by hand, alone, and look at every picture"]
fn docs_screenshots_of_the_demo() {
    if std::env::var("BOUNTY_BOARD_WRITE_SCREENSHOTS").as_deref() != Ok("1") {
        eprintln!("skipped: set BOUNTY_BOARD_WRITE_SCREENSHOTS=1 to write over docs/screenshots");
        return;
    }
    let app = on_tab("regionals");
    take(&app, "regionals");
    app.close();
    let app = on_tab("players");
    take(&app, "players");
    app.close();
    let app = on_tab("settings");
    to_the_top(&app, "settings", "settings-licence");
    take(&app, "settings-themes");
    app.close();
}

#[test]
#[ignore = "writes docs/screenshots/map.svg and fetches the real map tiles through ALL_PROXY: run by hand, alone"]
fn docs_screenshot_of_the_map_with_real_tiles() {
    if std::env::var("BOUNTY_BOARD_WRITE_SCREENSHOTS").as_deref() != Ok("1") {
        eprintln!(
            "skipped: set BOUNTY_BOARD_WRITE_SCREENSHOTS=1 to write over docs/screenshots/map.svg"
        );
        return;
    }
    let proxy = std::env::var("ALL_PROXY").expect("ALL_PROXY names the proxy the tiles go through");
    let launch = app()
        .environment(TWISTS_ENV, "real-tiles")
        .environment("ALL_PROXY", proxy);
    let app = App::drawn(launch);
    app.click("tab-map");
    app.wait_for("the tab", |state| state.page()["tab"] == "map");
    take(&app, "map");
    assert_eq!(app.errors(), "");
    app.close();
}
