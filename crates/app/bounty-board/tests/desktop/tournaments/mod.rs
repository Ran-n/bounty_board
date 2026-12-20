/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.219087
+ Revised: 	2026/12/20 12:26:04.971351
*/

//! The Tournaments tab in the whole window, on the demo world.

use super::on_tab;

#[test]
fn rendered_the_tournaments_tab_opens_from_the_rail() {
    let app = on_tab("regionals");
    let state = app.state();
    assert_eq!(state.page()["title"], "Tournaments");
    assert!(state.visible("nothing-yet").is_some(), "{state:?}"); // until its batch plugs it in
    app.close();
}
