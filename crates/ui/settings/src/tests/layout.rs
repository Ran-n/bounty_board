/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:52.616558
+ Revised: 	2026/12/20 15:58:52.616558
*/

//! The columns the switches stand in, and the names of chips.

use crate::layout::{slug, switch_columns};
use gpui::px;

#[test]
fn unit_the_switches_stand_in_as_many_columns_as_the_window_has_room_for() {
    let widths = [760.0, 767.0, 768.0, 1199.0, 1200.0, 2560.0];
    let columns = widths.map(|width| switch_columns(px(width)));
    assert_eq!(columns, [1, 1, 2, 2, 3, 3]);
}

#[test]
fn unit_a_name_in_an_id_has_no_spaces_or_capitals() {
    assert_eq!(slug("North America"), "north-america");
}
