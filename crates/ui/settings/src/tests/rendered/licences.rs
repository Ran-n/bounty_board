/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:02.739713
+ Revised: 	2026/12/23 21:55:14.941994
*/

//! The About section: what is in it, and where its links lead.

use super::{ABOUT, HEIGHT, TOP, assert_every_look, bring};
use crate::tests::pages::Found;

#[test]
fn rendered_what_the_app_is_and_who_makes_it() {
    let app = Found::New.open();
    let state = bring(&app, ABOUT);
    let parts =
        "icon logo version author company licence source releases changelog report third-party";
    for part in parts.split(' ') {
        let name = format!("about-{part}");
        assert!(state.visible(&name).is_some(), "{name}");
    }
    let about = state.whole(ABOUT.0).expect("About");
    assert!(
        about.height <= f64::from(HEIGHT) - TOP,
        "fits its window: {about:?}"
    );
    let tops: Vec<f64> = ["source", "releases", "changelog", "report", "third-party"]
        .map(|link| state.whole(&format!("about-{link}")).expect("a link").top)
        .to_vec();
    assert!(
        tops.iter().all(|top| (top - tops[0]).abs() < 1.0),
        "one row: {tops:?}"
    );
    assert_every_look(&app, "about", Some(ABOUT));
    bring(&app, ABOUT);
    app.click("about-company");
    app.wait_for("the company", |state| {
        state.links().last() == Some(&"https://breren.com")
    });
    app.click("about-licence");
    app.wait_for("the licence", |state| {
        let page = "https://github.com/Ran-n/bounty_board/blob/main/LICENSE";
        state.links().last() == Some(&page)
    });
    app.close();
}
