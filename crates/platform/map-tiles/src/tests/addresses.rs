/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:34.849542
+ Revised: 	2026/12/20 01:11:42.859253
*/

//! The tiles' addresses and where they are kept: the Python app's (`goldens/tiles.json`, from `ui/views/map.py`).

use super::light;
use crate::{ESRI_BASE, EsriTiles, service};
use bounty_board_http::testing::direct;
use bounty_board_map::{
    ESRI_ATTRIBUTION, ESRI_TERMS, OSM_COPYRIGHT, Shade, TILE_MAX_ZOOM, TileKey, TileLayer,
};
use serde_json::Value;
use std::path::Path;

fn template(tiles: &EsriTiles, layer: TileLayer) -> String {
    tiles
        .url(TileKey::new(layer, 7, 11, 13))
        .replace("/7/13/11", "/{z}/{y}/{x}")
}

#[test]
fn golden_tiles() {
    let golden: Value =
        serde_json::from_str(include_str!("../../goldens/tiles.json")).expect("the golden is JSON");
    let tiles = EsriTiles::new("cache", direct());
    for (name, shade) in [("light", Shade::Light), ("dark", Shade::Dark)] {
        let [base, names] = TileLayer::for_shade(shade);
        assert_eq!(template(&tiles, base), golden[name][0], "{name} base");
        assert_eq!(
            template(&tiles, names),
            golden[name][1],
            "{name} place names"
        );
    }
    assert_eq!(golden["max_zoom"], u64::from(TILE_MAX_ZOOM));
    assert_eq!(golden["attribution"], ESRI_ATTRIBUTION);
    assert_eq!(golden["terms"], ESRI_TERMS);
    assert_eq!(golden["osm_copyright"], OSM_COPYRIGHT);
}

#[test]
fn unit_the_address_is_zoom_row_column() {
    let tiles = EsriTiles::new("cache", direct()).with_base("http://127.0.0.1:9/x");
    assert_eq!(
        tiles.url(light(3, 5, 2)),
        "http://127.0.0.1:9/x/World_Light_Gray_Base/MapServer/tile/3/2/5"
    );
    assert!(ESRI_BASE.starts_with("https://server.arcgisonline.com/"));
}

#[test]
fn unit_a_tile_is_kept_by_service_zoom_column_and_row() {
    let tiles = EsriTiles::new("cache", direct());
    let key = TileKey::new(TileLayer::Reference(Shade::Dark), 4, 9, 6);
    assert_eq!(
        tiles.path_for(key),
        Path::new("cache/World_Dark_Gray_Reference/4/9/6.tile")
    );
    assert_eq!(
        service(TileLayer::Base(Shade::Dark)),
        "World_Dark_Gray_Base"
    );
}
