/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.866587
+ Revised: 	2026/12/20 12:26:04.394610
*/

//! The licence screen in the whole window: on a world whose app isn't activated.

use super::app;
use bounty_board::demo::TWISTS_ENV;
use bounty_board_ui_shared::harness::App;

#[test]
fn rendered_an_app_without_a_licence_shows_no_tab() {
    let app = App::drawn(app().environment(TWISTS_ENV, "unlicensed"));
    let state = app.state();
    assert_eq!(state.page()["locked"], true);
    assert!(state.names().iter().all(|name| !name.starts_with("tab-")));
    app.close();
}
