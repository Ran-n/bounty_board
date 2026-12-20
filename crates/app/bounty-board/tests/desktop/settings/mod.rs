/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.077654
+ Revised: 	2026/12/20 12:26:04.782446
*/

//! The Settings tab in the whole window, on the demo world.

use super::on_tab;

#[test]
fn rendered_the_settings_tab_opens_from_the_rail() {
    let app = on_tab("settings");
    let state = app.state();
    assert_eq!(state.page()["title"], "Settings");
    assert!(state.visible("nothing-yet").is_some(), "{state:?}"); // until its batch plugs it in
    app.close();
}
