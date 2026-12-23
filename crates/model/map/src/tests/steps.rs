/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:39:46.876031
+ Revised: 	2026/12/23 17:52:39.037525
*/

//! The arrow keys' next pin: the nearest within 45 degrees, a tie, and none.

use crate::{Way, next_place};

const FROM: (f64, f64) = (100.0, 100.0);

#[test]
fn unit_each_arrow_goes_to_the_nearest_place_its_way() {
    let places = [
        (100.0, 100.0), // where it is
        (130.0, 105.0),
        (110.0, 160.0),
        (60.0, 80.0),
        (95.0, 40.0),
        (300.0, 100.0),
    ];
    for (way, at) in [
        (Way::Right, 1),
        (Way::Down, 2),
        (Way::Left, 3),
        (Way::Up, 4),
    ] {
        assert_eq!(next_place(&places, FROM, way), Some(at), "{way:?}");
    }
}

#[test]
fn unit_a_place_is_that_way_up_to_45_degrees_and_no_further() {
    assert_eq!(next_place(&[(110.0, 110.0)], FROM, Way::Right), Some(0));
    assert_eq!(next_place(&[(110.0, 110.0)], FROM, Way::Down), Some(0));
    assert_eq!(next_place(&[(110.0, 111.0)], FROM, Way::Right), None);
}

#[test]
fn unit_of_two_places_as_near_the_straighter_goes_first() {
    let places = [(103.0, 104.0), (100.0, 105.0), (100.0, 105.0)];
    assert_eq!(next_place(&places, FROM, Way::Down), Some(1));
}

#[test]
fn unit_no_place_that_way_is_none() {
    assert_eq!(next_place(&[], FROM, Way::Up), None);
    assert_eq!(next_place(&[(100.0, 100.0)], FROM, Way::Up), None);
    assert_eq!(next_place(&[(100.0, 130.0)], FROM, Way::Up), None);
}

#[test]
fn unit_the_map_moves_a_quarter_of_itself() {
    let size = (800.0, 600.0);
    assert_eq!(Way::Left.pan(size), (200.0, 0.0));
    assert_eq!(Way::Right.pan(size), (-200.0, 0.0));
    assert_eq!(Way::Up.pan(size), (0.0, 150.0));
    assert_eq!(Way::Down.pan(size), (0.0, -150.0));
}
