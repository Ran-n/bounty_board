/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:34.896211
+ Revised: 	2026/12/20 17:50:22.031425
*/

//! A tournament's card on a real window: its badges, its prize table and the strip of saved players.

use super::{
    looks::{assert_every_look, assert_every_look_after, tell_again},
    pages::open_tournament,
};
use crate::harness::{App, State};
use serde_json::{Value, json};

fn says(app: &App, part: &str, value: &Value) -> State {
    app.wait_for(part, |state| state.page()[part] == *value)
}

#[test]
fn rendered_the_prize_table_and_its_pictures() {
    let app = open_tournament();
    app.click("tournament-7-prizes");
    says(&app, "prizes", &json!(true));
    let state = app.wait_for("the pictures", |state| {
        state.picture("prizes-7-1-0-picture-0-image").is_some()
    });
    let picture = state.picture("prizes-7-1-0-picture-0-image");
    let expected = (
        "https://img.test/playmat.webp",
        "Prize picture of Promotion Playmat x1",
    );
    assert_eq!(picture, Some(expected));
    assert_every_look(&app, "prizes");
    app.click("prizes-7-1-0-picture-1");
    app.wait_for("the picture, big", |state| {
        state.whole("prizes-7-1-0-stage-picture").is_some()
    });
    assert_every_look(&app, "prize_enlarged");
    app.click("tournament-7-prizes");
    says(&app, "heard", &json!(["Opened", "Opened"]));
    app.close();
}

/// A wide picture was fitted in a narrow place: lower than its neighbour, with an uneven gap between them.
#[test]
fn regression_a_prize_s_pictures_are_equally_tall_and_close_together() {
    let app = open_tournament();
    app.click("tournament-7-prizes");
    let near = |one: f64, other: f64| (one - other).abs() < 1.0;
    let place = |state: &State, at: usize| {
        let picture = state.whole(&format!("prizes-7-1-0-picture-{at}"));
        picture.expect("drawn")
    };
    let state = app.wait_for("the pictures' shapes", |state| {
        if state.whole("prizes-7-1-0-picture-1").is_none() {
            return false;
        }
        let (playmat, back) = (place(state, 0), place(state, 1));
        near(playmat.width, 84.0 * 320.0 / 180.0) && near(back.width, 60.0)
    });
    let (playmat, back) = (place(&state, 0), place(&state, 1));
    assert!(near(playmat.height, 84.0) && near(back.height, 84.0));
    assert!(near(playmat.top, back.top), "{playmat:?} {back:?}");
    let gap = back.left - (playmat.left + playmat.width);
    assert!(near(gap, 6.0), "{gap}");
    app.close();
}

#[test]
fn rendered_the_panels_buttons_say_what_they_do() {
    let app = open_tournament();
    let says = |part: &str, hint: &str| {
        app.hover(part);
        app.wait_for(hint, |state| state.hints() == [hint]);
    };
    says(
        "tournament-7-going",
        "Mark who's going and copy players' details",
    );
    app.click("tournament-7-prizes");
    app.wait_for("the pictures", |state| {
        state.whole("prizes-7-1-0-picture-0").is_some()
    });
    says("prizes-7-1-0-picture-0", "View bigger");
    app.close();
}

#[test]
fn rendered_who_is_going_and_their_details() {
    let app = open_tournament();
    app.click("tournament-7-going");
    says(&app, "players", &json!(true));
    app.click("strip-7-3-going");
    says(&app, "heard", &json!(["Opened", "Reread"]));
    says(&app, "going", &json!([3]));
    app.click("strip-7-3-1");
    let state = app.wait_for("the copy", |state| state.clipboard().is_some());
    assert_eq!(state.clipboard(), Some("+34 600 000 000"));
    assert_every_look_after(&app, "going", |app| {
        tell_again(app, |app| app.click("strip-7-3-1"));
    });
    app.hover("strip-7-3-going");
    app.wait_for("its hint", |state| {
        state.hints().iter().any(|hint| hint.contains("ana_op"))
    });
    app.close();
}
