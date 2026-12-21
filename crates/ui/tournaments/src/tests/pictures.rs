/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.780733
+ Revised: 	2026/12/21 05:08:37.475254
*/

//! The prize pictures of a card, enlarged in place and saved on this PC: the ported cases of
//! `tests/ui/test_types_players_prizes.py` about them.

use super::clicked::hint_of;
use super::pages::{Found, SAVED_ENV};
use super::rendered::opened;
use super::shown::drawn;
use bounty_board_ui_shared::harness::{App, scratch};
use serde_json::json;

const PLAYMAT: &str = "prizes-1-1-0-picture-0";
const STAGE: &str = "prizes-1-1-0-stage";

#[test]
fn rendered_card_prizes_enlarge_the_picture_in_place() {
    let app = opened(Found::Prizes);
    let state = app.wait_for("the playmat", |state| {
        state.picture(&format!("{PLAYMAT}-image")).is_some()
    });
    let words = &state.page()["cards"]["1"]["prize_words"];
    assert!(
        words
            .as_array()
            .is_some_and(|words| words.contains(&json!("More pictures"))),
        "the pack nobody's prize names: {words}"
    );
    assert!(state.whole("prizes-1-more-0-picture-0").is_some());
    assert_eq!(hint_of(&app, PLAYMAT), "View bigger", "the thumbnail");
    let small = state
        .picture(&format!("{PLAYMAT}-image"))
        .map(|(source, _)| source.to_owned());
    assert_eq!(
        small.as_deref(),
        Some("https://img.test/playmat.webp"),
        "the playmat's own picture beside its prize"
    );
    assert_eq!(state.whole(&format!("{STAGE}-picture")), None);
    app.click(PLAYMAT);
    let state = app.wait_for("the playmat, big", |state| {
        state.picture(&format!("{STAGE}-image")).is_some()
    });
    let (big, label) = state.picture(&format!("{STAGE}-image")).expect("drawn");
    assert_eq!(Some(big.to_owned()), small);
    assert!(label.starts_with("Prize picture of"), "{label}");
    assert!(
        state.whole(&format!("{STAGE}-counter")).is_none(),
        "one picture: no counter"
    );
    assert!(
        state.messages().is_empty() && state.links().is_empty(),
        "no dialog, and nothing went to the browser"
    );
    app.close();
}

#[test]
fn rendered_an_enlarged_picture_gets_small_again_by_its_close_button_or_a_click() {
    let app = opened(Found::Prizes);
    app.wait_for("the playmat", |state| state.visible(PLAYMAT).is_some());
    app.click(PLAYMAT);
    app.wait_for("the playmat, big", |state| {
        state.visible(&format!("{STAGE}-close")).is_some()
    });
    assert_eq!(hint_of(&app, &format!("{STAGE}-close")), "Close");
    app.click(&format!("{STAGE}-close"));
    app.wait_for("back to the thumbnails", |state| {
        state.whole(&format!("{STAGE}-picture")).is_none() && state.visible(PLAYMAT).is_some()
    });
    app.click(PLAYMAT);
    app.wait_for("the playmat, big", |state| {
        state.visible(&format!("{STAGE}-picture")).is_some()
    });
    let hint = hint_of(&app, &format!("{STAGE}-picture"));
    assert!(hint.ends_with("Show smaller"), "the frame: {hint}");
    app.click(&format!("{STAGE}-picture"));
    app.wait_for("small again", |state| {
        state.whole(&format!("{STAGE}-picture")).is_none()
    });
    app.close();
}

/// Prize pictures enlarge one at a time: no ‹ ›, no "1 / 1" counter.
#[test]
fn rendered_a_single_enlarged_picture_has_no_navigation() {
    let app = opened(Found::Prizes);
    app.wait_for("the playmat", |state| state.visible(PLAYMAT).is_some());
    app.click(PLAYMAT);
    let state = app.wait_for("the playmat, big", |state| {
        state.visible(&format!("{STAGE}-picture")).is_some()
    });
    for part in ["previous", "next", "counter"] {
        assert!(state.whole(&format!("{STAGE}-{part}")).is_none(), "{part}");
    }
    app.close();
}

#[test]
fn rendered_saved_prize_pictures_show_from_disk_and_still_open_online() {
    let folder = scratch();
    std::fs::write(folder.path().join("playmat.png"), drawn((320, 180))).expect("a saved copy");
    let launch = Found::Saved
        .launch()
        .environment(SAVED_ENV, folder.path().display().to_string());
    let app = App::drawn(launch);
    let saved = folder.path().join("playmat.png").display().to_string();
    let state = app.wait_for("the playmat", |state| {
        state.picture(&format!("{PLAYMAT}-image")).is_some()
    });
    assert_eq!(
        state
            .picture(&format!("{PLAYMAT}-image"))
            .map(|(source, _)| source),
        Some(saved.as_str())
    );
    app.click(PLAYMAT);
    let state = app.wait_for("the playmat, big", |state| {
        state.picture(&format!("{STAGE}-image")).is_some()
    });
    assert_eq!(
        state
            .picture(&format!("{STAGE}-image"))
            .map(|(source, _)| source),
        Some(saved.as_str())
    );
    app.click(&format!("{STAGE}-browser"));
    let state = app.wait_for("opened online", |state| !state.links().is_empty());
    assert_eq!(
        state.links(),
        ["https://img.test/playmat.webp"],
        "the online address, not the saved copy"
    );
    app.close();
}
