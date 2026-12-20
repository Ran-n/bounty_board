/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.982507
+ Revised: 	2026/12/20 12:26:04.590075
*/

//! The Players tab in the whole window, on the demo world.

use super::on_tab;

#[test]
fn rendered_the_players_tab_opens_from_the_rail() {
    let app = on_tab("players");
    let state = app.state();
    assert_eq!(state.page()["title"], "Players");
    assert!(state.visible("nothing-yet").is_some(), "{state:?}"); // until its batch plugs it in
    app.close();
}
