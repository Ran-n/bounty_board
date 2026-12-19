/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:32.125933
+ Revised: 	2026/12/15 19:35:40.699940
*/

//! `tests/ui/test_map_clusters.py`'s label placement: which side of its dot each label takes, or none.

use super::assert_approx;
use crate::{
    Block, LabelLayout, PixelBox, Side, Size, Spot, place_labels, project, unproject, view_box,
};
use bounty_board_core::geo::Coordinates;

const RIGHT: Option<Side> = Some(Side::Right);
const LEFT: Option<Side> = Some(Side::Left);

/// A spot with a 100 × 18 label.
fn label(latitude: f64, longitude: f64) -> Spot {
    Spot::new(latitude, longitude, 100.0, 18.0)
}

/// `place_labels` with dots `dot` wide, `gap` away, at `zoom`.
fn placed(spots: &[Spot], zoom: f64, dot: f64, gap: f64) -> Vec<Option<Side>> {
    place_labels(spots, &LabelLayout::new(zoom, dot, gap)).expect("no dots of their own")
}

fn placed_with(spots: &[Spot], layout: &LabelLayout<'_>) -> Vec<Option<Side>> {
    place_labels(spots, layout).expect("a dot per spot")
}

fn here(latitude: f64, longitude: f64) -> Coordinates {
    Coordinates::new(latitude, longitude)
}

#[test]
fn test_far_apart_labels_all_go_right() {
    let spots = [label(41.15, -8.61), label(-33.87, 151.21)];
    assert_eq!(placed(&spots, 2.0, 16.0, 4.0), [RIGHT, RIGHT]);
}

#[test]
fn test_a_label_that_would_cover_an_earlier_label_goes_left() {
    // A few pixels apart at zoom 4.
    let (porto, braga) = (label(41.15, -8.61), label(41.55, -8.42));
    assert_eq!(placed(&[porto, braga], 4.0, 16.0, 4.0), [RIGHT, LEFT]);
    // The order given is the priority.
    assert_eq!(placed(&[braga, porto], 4.0, 16.0, 4.0), [RIGHT, LEFT]);
    assert_eq!(placed(&[porto, braga], 10.0, 16.0, 4.0), [RIGHT, RIGHT]);
}

#[test]
fn test_a_label_never_covers_a_dot() {
    // ~73 px apart at zoom 10: west's 100 px label reaches east's dot.
    let (west, east) = (label(0.0, 0.0), label(0.0, 0.1));
    assert_eq!(placed(&[west, east], 10.0, 16.0, 4.0), [LEFT, RIGHT]);
    // Nor a block such as home.
    let blocks = [Block::new(0.0, 0.1, 30.0)];
    let layout = LabelLayout {
        blocks: &blocks,
        ..LabelLayout::new(10.0, 16.0, 4.0)
    };
    assert_eq!(placed_with(&[west], &layout), [LEFT]);
}

#[test]
fn test_a_label_with_no_free_side_is_left_off() {
    let (west, middle, east) = (label(0.0, -0.1), label(0.0, 0.0), label(0.0, 0.1));
    assert_eq!(
        placed(&[middle, west, east], 10.0, 16.0, 4.0),
        [None, LEFT, RIGHT]
    );
    let blocks = [Block::new(0.0, -0.1, 30.0), Block::new(0.0, 0.1, 30.0)];
    let layout = LabelLayout {
        blocks: &blocks,
        ..LabelLayout::new(10.0, 16.0, 4.0)
    };
    assert_eq!(placed_with(&[middle], &layout), [None]);
}

#[test]
fn test_a_label_stays_inside_the_view() {
    let spot = label(0.0, 0.0);
    let (x, y) = project(0.0, 0.0, 10.0);
    let size = Size::new(1000.0, 500.0);
    let room = view_box(here(0.0, 0.0), 10.0, size);
    for (actual, expected) in [
        (room.left, x - 500.0),
        (room.top, y - 250.0),
        (room.right, x + 500.0),
        (room.bottom, y + 250.0),
    ] {
        assert_approx(actual, expected);
    }
    // The point ~437 px right of the middle: 63 px from the edge.
    let by_right_edge = view_box(here(0.0, -0.6), 10.0, size);
    let by_left_edge = view_box(here(0.0, 0.6), 10.0, size);
    let within = |view: PixelBox| {
        let layout = LabelLayout {
            view: Some(view),
            ..LabelLayout::new(10.0, 16.0, 4.0)
        };
        placed_with(&[spot], &layout)
    };
    assert_eq!(within(room), [RIGHT]);
    assert_eq!(within(by_right_edge), [LEFT]);
    assert_eq!(within(by_left_edge), [RIGHT]);
    // No room either side.
    let narrow = view_box(here(0.0, 0.0), 10.0, Size::new(100.0, 500.0));
    assert_eq!(within(narrow), [None]);
}

#[test]
fn test_labels_above_each_other_both_go_right() {
    // ~36 px apart vertically at zoom 10, labels 18 px tall.
    let (above, below) = (label(0.05, 0.0), label(0.0, 0.0));
    assert_eq!(placed(&[above, below], 10.0, 16.0, 4.0), [RIGHT, RIGHT]);
}

/// Every dot was counted as `dot` wide, so a label could cover the edge of the selected pin's bigger dot.
#[test]
fn regression_a_bigger_dot_blocks_the_labels_that_would_cover_it() {
    let (x, y) = project(0.0, 0.0, 10.0);
    let selected = Spot::new(0.0, 0.0, 0.0, 0.0);
    let (lat, lon) = unproject(x - 50.0, y - 18.0, 10.0);
    let above_left = Spot::new(lat, lon, 100.0, 18.0);
    // Its right label spans 9 to 27 px above the dot's centre: clear of a 16 px dot, across a 40 px one.
    assert_eq!(
        placed(&[selected, above_left], 10.0, 16.0, 4.0),
        [None, RIGHT]
    );
    let dots = [40.0, 16.0];
    let layout = LabelLayout {
        dots: Some(&dots),
        ..LabelLayout::new(10.0, 16.0, 4.0)
    };
    assert_eq!(placed_with(&[selected, above_left], &layout), [None, LEFT]);
}

#[test]
fn regression_a_bigger_dot_pushes_its_own_label_further_out() {
    let (x, y) = project(0.0, 0.0, 10.0);
    let (lat, lon) = unproject(x + 130.0, y, 10.0);
    let (big, neighbour) = (
        Spot::new(0.0, 0.0, 100.0, 18.0),
        Spot::new(lat, lon, 0.0, 0.0),
    );
    // The neighbour's dot starts 122 px right: a 16 px dot's label ends at 112, a 40 px dot's at 124.
    assert_eq!(placed(&[big, neighbour], 10.0, 16.0, 4.0), [RIGHT, None]);
    let dots = [40.0, 16.0];
    let layout = LabelLayout {
        dots: Some(&dots),
        ..LabelLayout::new(10.0, 16.0, 4.0)
    };
    assert_eq!(placed_with(&[big, neighbour], &layout), [LEFT, None]);
}

#[test]
fn test_a_spot_without_a_label_gets_none_but_its_dot_still_blocks() {
    let (dot_only, beside) = (Spot::new(0.0, 0.1, 0.0, 0.0), label(0.0, 0.0));
    assert_eq!(placed(&[dot_only, beside], 10.0, 16.0, 4.0), [None, LEFT]);
}

#[test]
fn unit_dots_of_another_count_than_the_spots_are_refused() {
    let dots = [16.0];
    let layout = LabelLayout {
        dots: Some(&dots),
        ..LabelLayout::new(10.0, 16.0, 4.0)
    };
    let error = place_labels(&[label(0.0, 0.0), label(1.0, 1.0)], &layout).unwrap_err();
    assert_eq!(error.to_string(), "1 dot diameters for 2 spots");
}

#[test]
fn unit_a_side_is_named_as_the_python_app_names_it() {
    assert_eq!([Side::Right.name(), Side::Left.name()], ["right", "left"]);
}
