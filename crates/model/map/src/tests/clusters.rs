/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.974230
+ Revised: 	2026/12/15 19:35:40.659679
*/

//! `tests/ui/test_map_clusters.py`: projection, venues sharing a dot, text widths, and the zoom that fits a set
//! of points (label placement is in `labels`).

use super::{assert_approx, assert_approx_pair};
use crate::{
    EM_REGULAR, Fit, Size, Spot, TILE_SIZE, Weight, centre, centroid, fit_zoom, project, stack,
    text_width, unproject,
};
use bounty_board_core::geo::Coordinates;

const PORTO: Spot = Spot {
    latitude: 41.15,
    longitude: -8.61,
    width: 150.0,
    height: 56.0,
};
const BORDEAUX: Spot = Spot {
    latitude: 44.84,
    longitude: -0.58,
    width: 150.0,
    height: 56.0,
};
const SYDNEY: Spot = Spot {
    latitude: -33.87,
    longitude: 151.21,
    width: 150.0,
    height: 56.0,
};

fn here(latitude: f64, longitude: f64) -> Coordinates {
    Coordinates::new(latitude, longitude)
}

#[test]
fn test_text_width_grows_with_length_and_size_and_bold_is_wider() {
    assert_eq!(text_width("", 10.0, Weight::Regular), 0.0);
    assert_approx(
        text_width("Porto", 10.0, Weight::Regular),
        2.0 * text_width("Porto", 5.0, Weight::Regular),
    );
    assert!(
        text_width("Bordeaux", 10.0, Weight::Regular) > text_width("Porto", 10.0, Weight::Regular)
    );
    assert!(text_width("Porto", 10.0, Weight::Bold) > text_width("Porto", 10.0, Weight::Regular));
}

#[test]
fn test_a_full_width_character_counts_as_a_whole_em() {
    assert_approx(text_width("月", 10.0, Weight::Regular), 10.0);
    assert_approx(text_width("月", 10.0, Weight::Bold), 10.0);
    assert_approx(
        text_width("10月28日", 10.0, Weight::Regular),
        2.0 * 10.0 + 4.0 * 10.0 * EM_REGULAR,
    );
}

#[test]
fn test_unproject_undoes_project() {
    for (lat, lon, zoom) in [(41.15, -8.61, 6.0), (-33.87, 151.21, 2.0), (0.0, 0.0, 0.0)] {
        let (x, y) = project(lat, lon, zoom);
        assert_approx_pair(unproject(x, y, zoom), (lat, lon));
    }
}

#[test]
fn test_centre_is_the_middle_of_the_points_in_map_pixels() {
    let ((x0, y0), (x1, y1)) = (project(41.15, -8.61, 6.0), project(44.84, -0.58, 6.0));
    let (lat, lon) = centre(&[PORTO, BORDEAUX]).expect("two spots");
    assert_approx_pair(project(lat, lon, 6.0), ((x0 + x1) / 2.0, (y0 + y1) / 2.0));
    assert_approx_pair(
        centre(&[PORTO, BORDEAUX, SYDNEY]).expect("spots"),
        centre(&[SYDNEY, PORTO, BORDEAUX]).expect("spots"),
    );
}

#[test]
fn unit_no_spots_have_no_centre_and_no_centroid() {
    assert_eq!(centre(&[]), None);
    assert_eq!(centroid(&[]), None);
}

fn fit(width: f64, height: f64, padding: f64, max_zoom: f64) -> Fit {
    Fit {
        size: Size::new(width, height),
        padding,
        max_zoom,
    }
}

#[test]
fn test_fit_zoom_fits_the_points_in_the_view() {
    let z = fit_zoom(
        &[here(41.15, -8.61), here(44.84, -0.58)],
        &fit(1000.0, 560.0, 64.0, 18.0),
    );
    let ((x0, y0), (x1, y1)) = (project(41.15, -8.61, z), project(44.84, -0.58, z));
    let fill = ((x1 - x0).abs() / (1000.0 - 128.0)).max((y1 - y0).abs() / (560.0 - 128.0));
    assert_approx(fill, 1.0);
}

#[test]
fn test_fit_zoom_is_capped_and_needs_two_points() {
    let view = fit(1000.0, 560.0, 64.0, 9.0);
    assert_eq!(
        fit_zoom(&[here(41.15, -8.61), here(41.1501, -8.6101)], &view),
        9.0
    );
    assert_eq!(fit_zoom(&[here(41.15, -8.61)], &view), 9.0);
}

#[test]
fn test_stack_keeps_far_spots_apart() {
    assert_eq!(
        stack(&[PORTO, BORDEAUX, SYDNEY], 2.0, 9.0),
        [vec![0], vec![1], vec![2]]
    );
}

#[test]
fn test_stack_merges_spots_within_the_radius_and_splits_them_as_the_zoom_rises() {
    // ~3 px from Porto at zoom 2.
    let braga = Spot::new(41.55, -8.42, 18.0, 18.0);
    assert_eq!(
        stack(&[PORTO, braga, SYDNEY], 2.0, 9.0),
        [vec![0, 1], vec![2]]
    );
    assert_eq!(
        stack(&[PORTO, braga, SYDNEY], 6.0, 9.0),
        [vec![0], vec![1], vec![2]]
    );
}

#[test]
fn test_stack_groups_greedily_around_the_first_spot() {
    // ~73 px apart in a row at zoom 10.
    let (a, b, c) = (
        Spot::new(0.0, 0.0, 1.0, 1.0),
        Spot::new(0.0, 0.1, 1.0, 1.0),
        Spot::new(0.0, 0.2, 1.0, 1.0),
    );
    assert_eq!(stack(&[a, b, c], 10.0, 100.0), [vec![0, 1], vec![2]]);
}

#[test]
fn test_centroid_of_one_spot_is_that_spot() {
    assert_approx_pair(centroid(&[PORTO]).expect("a spot"), (41.15, -8.61));
}

#[test]
fn test_centroid_is_the_middle_in_mercator_even_far_north() {
    let (lat, lon) = centroid(&[
        Spot::new(10.0, -5.0, 1.0, 1.0),
        Spot::new(-10.0, 5.0, 1.0, 1.0),
    ])
    .expect("two spots");
    assert!(lat.abs() <= 1e-9 && lon.abs() <= 1e-9, "({lat}, {lon})");
    let north = centroid(&[
        Spot::new(60.0, 0.0, 1.0, 1.0),
        Spot::new(70.0, 0.0, 1.0, 1.0),
    ])
    .expect("two spots");
    let ((_, y0), (_, y1)) = (project(60.0, 0.0, 0.0), project(70.0, 0.0, 0.0));
    assert_approx(project(north.0, north.1, 0.0).1, (y0 + y1) / 2.0);
    // Mercator stretches the north: the middle is above the mean latitude.
    assert!(north.0 > 65.0);
}

#[test]
fn test_stack_with_no_radius_keeps_every_spot_alone() {
    assert_eq!(stack(&[PORTO, PORTO], 5.0, 0.0), [vec![0], vec![1]]);
}
#[test]
fn test_project_puts_the_origin_mid_world_and_doubles_per_zoom() {
    assert_approx_pair(project(0.0, 0.0, 0.0), (TILE_SIZE / 2.0, TILE_SIZE / 2.0));
    assert_approx_pair(project(0.0, 180.0, 1.0), (2.0 * TILE_SIZE, TILE_SIZE));
    let north = project(60.0, 0.0, 3.0).1;
    assert!(north < project(0.0, 0.0, 3.0).1, "north is up");
    // Poles clamp to the tile edge.
    assert_approx(project(90.0, 0.0, 0.0).1, project(85.0511, 0.0, 0.0).1);
}
