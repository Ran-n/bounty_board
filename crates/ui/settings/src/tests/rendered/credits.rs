/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:02.739713
+ Revised: 	2026/12/20 22:50:23.756711
*/

//! The About section, and the Credits page behind its small link.

use super::{ABOUT, assert_every_look, bring};
use crate::{credits::works, layout::slug, tests::pages::Found};
use bounty_board_ui_shared::harness::{App, Key, Notches};
use serde_json::{Value, json};

fn open_credits(app: &App) {
    bring(app, ABOUT);
    app.click("about-credits");
    app.wait_for("the credits", |state| {
        state.visible("credit-font").is_some()
    });
}

#[test]
fn rendered_what_the_app_is_and_who_makes_it() {
    let app = Found::New.open();
    let state = bring(&app, ABOUT);
    let parts = "icon logo version author company licence source releases changelog report credits";
    for part in parts.split(' ') {
        let name = format!("about-{part}");
        assert!(state.visible(&name).is_some(), "{name}");
    }
    assert_every_look(&app, "about", Some(ABOUT));
    bring(&app, ABOUT);
    let licence = format!("{}/blob/main/LICENSE", crate::sections::about::REPOSITORY);
    for (name, page) in [
        ("about-company", "https://breren.com"),
        ("about-licence", licence.as_str()),
    ] {
        app.click(name);
        app.wait_for(name, |state| state.links().last() == Some(&page));
    }
    app.close();
}

#[test]
fn rendered_the_credits_name_whose_work_is_in_the_app() {
    let app = Found::New.open();
    open_credits(&app);
    assert!(app.state().whole("about-credits").is_none());
    assert_every_look(&app, "credits", None);
    let open = |expected: &[&str]| {
        app.wait_for("the licences", |state| {
            state.page()["credits"]["open"] == json!(expected)
        });
    };
    let first = works().libraries[0].to_string();
    let first = format!("credit-{}", slug(&first));
    app.click(&first);
    open(&["Library(0)"]);
    assert_every_look(&app, "credits_licence", None);
    app.click(&first);
    open(&[]);
    app.click("credit-font");
    open(&["Font"]);
    app.click("credit-font");
    open(&[]);
    app.wheel("credits", Notches::Down(40));
    app.wait_for("the libraries", |state| {
        state.visible("credit-font").is_none()
    });
    app.close();
}

#[test]
fn rendered_the_credits_go_back_to_the_settings() {
    let app = Found::New.open();
    for leave in [
        |app: &App| app.click("credits-back"),
        |app: &App| app.press(Key::Escape),
    ] {
        open_credits(&app);
        leave(&app);
        let state = app.wait_for("the settings", |state| state.whole(ABOUT.0).is_some());
        assert_eq!(state.page()["credits"], Value::Null);
    }
    app.close();
}
