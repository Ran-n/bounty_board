/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:31.198773
+ Revised: 	2026/12/15 19:35:31.198773
*/

//! The pure cases of `tests/ui/test_map_fixes.py`: a venue without coordinates is refused, and failing tiles
//! are said once per map (the tab that shows the note is phase 3's).

use crate::{
    ESRI_ATTRIBUTION, Shade, TILE_MAX_ZOOM, TILES_UNAVAILABLE, TileError, TileKey, TileLayer,
    TileOutage, VenueWithoutCoordinates, located,
};
use bounty_board_core::geo::Coordinates;
use bounty_board_core::log_capture::logs_at;

#[test]
fn test_a_venue_without_coordinates_is_refused_by_the_map() {
    let refused = located(None).unwrap_err();
    assert_eq!(refused, VenueWithoutCoordinates);
    assert!(refused.to_string().contains("without coordinates"));
    let here = Coordinates::new(41.0, -8.0);
    assert_eq!(located(Some(here)), Ok(here));
}

/// Offline, the basemap was blank and nothing said why.
#[test]
fn regression_failed_tiles_say_so_once_and_log_one_warning() {
    let outage = TileOutage::default();
    assert!(!outage.is_down());
    let (shown, log) = logs_at(tracing::Level::WARN, || {
        // One call per failed tile, of both layers.
        (0..11).filter(|_| outage.failed()).count()
    });
    assert_eq!(shown, 1, "the note is shown (and the page updated) once");
    assert!(outage.is_down());
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(lines[0].contains("WARN"), "{log}");
    assert!(
        lines[0].contains(
            "bounty_board::map: map tiles failed to load; the basemap stays blank (offline?)"
        ),
        "{log}"
    );
    bounty_board_i18n::choose("en");
    assert_eq!(
        TileOutage::note(),
        "Map tiles unavailable: check the connection."
    );
    assert_eq!(TILES_UNAVAILABLE, "map.tiles_unavailable");
}

#[test]
fn test_a_rebuilt_map_forgets_the_tile_failure() {
    let outage = TileOutage::default();
    assert!(outage.failed());
    outage.reset();
    assert!(!outage.is_down());
    assert!(outage.failed(), "a rebuilt map says so again");
}

#[test]
fn unit_each_shade_has_a_base_and_a_place_name_layer() {
    assert_eq!(
        TileLayer::for_shade(Shade::Dark),
        [
            TileLayer::Base(Shade::Dark),
            TileLayer::Reference(Shade::Dark)
        ]
    );
    assert_eq!(
        TileLayer::for_shade(Shade::Light),
        [
            TileLayer::Base(Shade::Light),
            TileLayer::Reference(Shade::Light)
        ]
    );
    assert_eq!(
        ESRI_ATTRIBUTION,
        "Esri, HERE, Garmin and the GIS user community"
    );
}

#[test]
fn unit_a_tile_exists_up_to_the_closest_zoom_and_inside_its_grid() {
    let base = TileLayer::Base(Shade::Light);
    assert!(TileKey::new(base, 0, 0, 0).in_range());
    assert!(!TileKey::new(base, 0, 1, 0).in_range());
    assert!(!TileKey::new(base, 0, 0, 1).in_range());
    assert!(TileKey::new(base, 3, 7, 7).in_range());
    assert!(!TileKey::new(base, 3, 8, 7).in_range());
    let last = (1u32 << TILE_MAX_ZOOM) - 1;
    assert!(TileKey::new(base, TILE_MAX_ZOOM, last, last).in_range());
    assert!(!TileKey::new(base, TILE_MAX_ZOOM + 1, 0, 0).in_range());
    assert!(!TileKey::new(base, 200, 0, 0).in_range());
    let key = TileKey::new(base, 5, 3, 9);
    assert_eq!(key.to_string(), "5/3/9");
    assert_eq!(
        TileError::OutOfRange(key).to_string(),
        "tile 5/3/9 is outside the map"
    );
    assert_eq!(
        TileError::Unavailable("offline".into()).to_string(),
        "tile unavailable: offline"
    );
    assert_eq!(
        TileError::Undecodable("junk".into()).to_string(),
        "tile unreadable: junk"
    );
}

#[test]
fn unit_a_tile_shows_its_size_not_its_pixels() {
    let tile = crate::Tile {
        width: 2,
        height: 1,
        rgba: vec![0; 8],
    };
    assert_eq!(format!("{tile:?}"), "Tile(2×1)");
}
