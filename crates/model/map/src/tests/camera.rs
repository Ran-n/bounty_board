/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:02:58.002384
+ Revised: 	2026/12/21 02:02:58.002384
*/

//! The Map tab's camera: kept, framed, zoomed, dragged, and the tiles it shows.

use super::{
    assert_approx, assert_approx_pair,
    made_up::{BORDEAUX, PORTO, SYDNEY},
};
use crate::{
    Camera, EUROPE, FIT_MAX_ZOOM, FOCUS_ZOOM, GUESS_VIEW, LONE_ZOOM, MAX_ZOOM, MIN_ZOOM, Shade,
    Size, TILE_SIZE, TileLayer, project, tile_zoom, tiles_in_view,
};
use bounty_board_core::geo::Coordinates;
use bounty_board_settings::view_state::MapFilters;

fn pair(place: Coordinates) -> (f64, f64) {
    (place.latitude, place.longitude)
}

#[test]
fn unit_a_camera_stays_inside_the_zooms_and_the_world() {
    let far = Camera::new(Coordinates::new(89.0, 190.0), 30.0);
    assert_eq!(far.zoom, MAX_ZOOM);
    assert_approx_pair(pair(far.centre), (85.0511, -170.0));
    assert_eq!(Camera::new(EUROPE, 0.0).zoom, MIN_ZOOM);
    assert_eq!(Camera::new(PORTO, 4.0).zoomed(30.0).zoom, MAX_ZOOM);
    assert_eq!(Camera::new(PORTO, 4.0).zoomed(-1.0).zoom, 3.0);
}

#[test]
fn unit_a_camera_is_saved_only_whole() {
    assert_eq!(Camera::saved(&MapFilters::default()), None);
    let mut saved = MapFilters {
        center_latitude: Some(41.0),
        ..MapFilters::default()
    };
    assert_eq!(Camera::saved(&saved), None, "no longitude, no zoom");
    let camera = Camera::new(Coordinates::new(41.0, -8.0), 7.5);
    camera.save_into(&mut saved);
    assert_eq!(
        (saved.center_latitude, saved.center_longitude, saved.zoom),
        (Some(41.0), Some(-8.0), Some(7.5))
    );
    assert_eq!(Camera::saved(&saved), Some(camera));
}

#[test]
fn unit_framing_shows_every_point_or_the_one_there_is() {
    let none = Camera::framing(&[], GUESS_VIEW);
    assert_eq!((none.centre, none.zoom), (EUROPE, LONE_ZOOM));
    let one = Camera::framing(&[PORTO], GUESS_VIEW);
    assert_eq!((one.centre, one.zoom), (PORTO, LONE_ZOOM));
    let all = Camera::framing(&[PORTO, BORDEAUX, SYDNEY], GUESS_VIEW);
    assert!(MIN_ZOOM <= all.zoom && all.zoom < FOCUS_ZOOM, "{all:?}");
    for place in [PORTO, BORDEAUX, SYDNEY] {
        let (x, y) = all.screen_of(GUESS_VIEW, place);
        assert!((0.0..=GUESS_VIEW.width).contains(&x), "{place:?} at {x}");
        assert!((0.0..=GUESS_VIEW.height).contains(&y), "{place:?} at {y}");
    }
    let near = Camera::framing(&[PORTO, Coordinates::new(41.16, -8.6)], GUESS_VIEW);
    assert_eq!(
        near.zoom, FIT_MAX_ZOOM,
        "never closer than a framing may go"
    );
    let big = Camera::framing(&[PORTO, BORDEAUX], Size::new(2400.0, 1600.0));
    let small = Camera::framing(&[PORTO, BORDEAUX], Size::new(600.0, 400.0));
    assert!(big.zoom > small.zoom, "a bigger map frames tighter");
}

#[test]
fn unit_a_place_and_its_pixel_go_both_ways() {
    let camera = Camera::new(PORTO, 6.0);
    let size = Size::new(800.0, 600.0);
    assert_approx_pair(camera.screen_of(size, PORTO), (400.0, 300.0));
    let place = camera.place_at(size, (650.0, 120.0));
    assert_approx_pair(camera.screen_of(size, place), (650.0, 120.0));
}

#[test]
fn unit_a_drag_moves_what_is_under_the_pointer_with_it() {
    let camera = Camera::new(PORTO, 6.0);
    let size = Size::new(800.0, 600.0);
    let held = camera.place_at(size, (300.0, 200.0));
    let dragged = camera.panned(50.0, -20.0);
    assert_approx_pair(dragged.screen_of(size, held), (350.0, 180.0));
    assert_eq!(dragged.zoom, 6.0);
}

#[test]
fn unit_the_wheel_zooms_about_the_pointer() {
    let camera = Camera::new(PORTO, 6.0);
    let size = Size::new(800.0, 600.0);
    let under = camera.place_at(size, (100.0, 500.0));
    let closer = camera.zoomed_at(1.5, size, (100.0, 500.0));
    assert_approx(closer.zoom, 7.5);
    assert_approx_pair(closer.screen_of(size, under), (100.0, 500.0));
    assert_eq!(camera.zoomed_at(40.0, size, (0.0, 0.0)).zoom, MAX_ZOOM);
}

#[test]
fn unit_tiles_come_at_the_nearest_whole_zoom_up_to_the_closest() {
    assert_eq!(tile_zoom(5.4), 5);
    assert_eq!(tile_zoom(5.5), 6);
    assert_eq!(tile_zoom(MAX_ZOOM), 16);
    assert_eq!(tile_zoom(-3.0), 0);
}

#[test]
fn unit_the_tiles_in_view_cover_it_base_then_names() {
    let camera = Camera::new(PORTO, 6.0);
    let size = Size::new(800.0, 600.0);
    let tiles = tiles_in_view(&camera, size, Shade::Dark);
    let (base, names) = tiles.split_at(tiles.len() / 2);
    assert!(
        base.iter()
            .all(|tile| tile.key.layer == TileLayer::Base(Shade::Dark))
    );
    assert!(
        names
            .iter()
            .all(|tile| tile.key.layer == TileLayer::Reference(Shade::Dark))
    );
    let (x, y) = project(PORTO.latitude, PORTO.longitude, 6.0);
    let middle = base.iter().find(|tile| {
        (tile.left..tile.left + tile.size).contains(&400.0)
            && (tile.top..tile.top + tile.size).contains(&300.0)
    });
    let middle = middle.expect("a tile under the middle");
    assert_eq!(middle.key.zoom, 6);
    assert_eq!(
        (middle.key.x, middle.key.y),
        ((x / TILE_SIZE) as u32, (y / TILE_SIZE) as u32)
    );
    assert_approx(middle.size, TILE_SIZE);
    let left = base
        .iter()
        .map(|tile| tile.left)
        .fold(f64::INFINITY, f64::min);
    let right = base
        .iter()
        .map(|tile| tile.left + tile.size)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(left <= 0.0 && right >= 800.0);
}

#[test]
fn unit_past_the_closest_tiles_they_are_drawn_bigger_and_the_world_repeats() {
    let close = tiles_in_view(
        &Camera::new(PORTO, MAX_ZOOM),
        Size::new(400.0, 300.0),
        Shade::Light,
    );
    assert!(
        close
            .iter()
            .all(|tile| tile.key.zoom == 16 && (tile.size - 4.0 * TILE_SIZE).abs() < 1e-9)
    );
    let wide = tiles_in_view(
        &Camera::new(Coordinates::new(0.0, 179.0), 2.0),
        Size::new(2000.0, 300.0),
        Shade::Light,
    );
    assert!(wide.iter().all(|tile| tile.key.in_range()), "{wide:?}");
    assert!(wide.iter().any(|tile| tile.key.x == 0) && wide.iter().any(|tile| tile.key.x == 3));
    let top = tiles_in_view(
        &Camera::new(Coordinates::new(85.0, 0.0), 2.0),
        Size::new(400.0, 2000.0),
        Shade::Light,
    );
    assert!(
        top.iter().all(|tile| tile.key.y < 4),
        "no row past the world's edges"
    );
}
