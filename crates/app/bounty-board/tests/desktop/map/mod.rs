/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.934037
+ Revised: 	2026/12/20 12:26:04.493575
*/

//! The Map tab in the whole window, on the demo world.

use super::on_tab;

#[test]
fn rendered_the_map_tab_opens_from_the_rail() {
    let app = on_tab("map");
    let state = app.state();
    assert_eq!(state.page()["title"], "Map");
    assert!(state.visible("nothing-yet").is_some(), "{state:?}"); // until its batch plugs it in
    app.close();
}
