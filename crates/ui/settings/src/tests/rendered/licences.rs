/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:02.739713
+ Revised: 	2026/12/22 14:28:51.203812
*/

//! The About section, and the licence fold in it with the third-party licences at its bottom.

use super::{ABOUT, HEIGHT, TOP, assert_every_look, bring};
use crate::{layout::slug, licences::works, tests::pages::Found};
use bounty_board_ui_shared::harness::{App, Notches, State};
use serde_json::json;

/// Notches of one wheel turn over the fold's list: less than the list's height, so no row is passed unseen.
const TURN: u8 = 4;

fn open_fold(app: &App) {
    bring(app, ABOUT);
    app.click("about-read-licence");
    app.wait_for("the licence", |state| state.visible("licences").is_some());
}

fn fold_opened(app: &App, expected: &[&str]) {
    app.wait_for("the licences", |state| {
        state.page()["licences"]["open"] == json!(expected)
    });
}

/// Turn the wheel over the fold's list, a turn at a time, until `name` is in sight.
fn wheel_to(app: &App, name: &str) -> State {
    for _ in 0..400 {
        let state = app.state();
        if state.visible(name).is_some() {
            return state;
        }
        app.wheel("licences", Notches::Down(TURN));
        // A frame drawn after the turn was posted comes once the window has handled it.
        app.wait_for("the turn", |turned| turned.frame() > state.frame());
    }
    app.wait_for(name, |state| state.visible(name).is_some())
}

#[test]
fn rendered_what_the_app_is_and_who_makes_it() {
    let app = Found::New.open();
    let state = bring(&app, ABOUT);
    let parts =
        "icon logo version author company licence read-licence source releases changelog report";
    for part in parts.split(' ') {
        let name = format!("about-{part}");
        assert!(state.visible(&name).is_some(), "{name}");
    }
    let about = state.whole(ABOUT.0).expect("About");
    assert!(
        about.height <= f64::from(HEIGHT) - TOP,
        "fits its window: {about:?}"
    );
    let tops: Vec<f64> = ["source", "releases", "changelog", "report"]
        .map(|link| state.whole(&format!("about-{link}")).expect("a link").top)
        .to_vec();
    assert!(
        tops.iter().all(|top| (top - tops[0]).abs() < 1.0),
        "one row: {tops:?}"
    );
    assert!(
        state.whole("licences").is_none(),
        "closed, the fold shows no licence"
    );
    assert_every_look(&app, "about", Some(ABOUT));
    bring(&app, ABOUT);
    app.click("about-company");
    app.wait_for("the company", |state| {
        state.links().last() == Some(&"https://breren.com")
    });
    app.close();
}

#[test]
fn rendered_the_licence_fold_holds_the_third_party_licences_at_its_bottom() {
    let app = Found::New.open();
    open_fold(&app);
    assert_every_look(&app, "about_licence", Some(ABOUT));
    bring(&app, ABOUT);
    assert!(
        app.state().visible("licence-third-party").is_none(),
        "the app's own licence first"
    );
    wheel_to(&app, "licence-third-party");
    wheel_to(&app, "licence-font");
    app.click("licence-font");
    fold_opened(&app, &["Font"]);
    app.click("licence-font");
    fold_opened(&app, &[]);
    let first = format!("licence-{}", slug(&works().libraries[0].to_string()));
    wheel_to(&app, &first);
    app.click(&first);
    fold_opened(&app, &["Library(0)"]);
    app.click(&first);
    fold_opened(&app, &[]);
    bring(&app, ABOUT);
    app.click("about-read-licence");
    app.wait_for("the fold closed", |state| state.whole("licences").is_none());
    app.close();
}
