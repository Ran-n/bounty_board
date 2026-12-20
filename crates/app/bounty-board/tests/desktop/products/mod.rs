/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:50.030054
+ Revised: 	2026/12/20 12:26:04.685482
*/

//! The Products tab in the whole window, on the demo world.

use super::on_tab;

#[test]
fn rendered_the_products_tab_opens_from_the_rail() {
    let app = on_tab("products");
    let state = app.state();
    assert_eq!(state.page()["title"], "Products");
    assert!(state.visible("nothing-yet").is_some(), "{state:?}"); // until its batch plugs it in
    app.close();
}
