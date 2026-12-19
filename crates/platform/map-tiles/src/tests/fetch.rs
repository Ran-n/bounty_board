/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:35.102294
+ Revised: 	2026/12/15 19:35:35.102294
*/

//! Fetching a tile from the (local) server: the address asked, the identity sent, decoding JPEG and PNG, and
//! what is refused without being kept.

use super::server::{Reply, TileServer};
use super::{jpeg, light, png, tiles};
use bounty_board_http::USER_AGENT;
use bounty_board_map::{Shade, TileError, TileKey, TileLayer, TileSource};
use std::net::TcpListener;

#[test]
fn unit_a_tile_is_fetched_decoded_and_kept() {
    let body = png([10, 20, 30]);
    let served = body.clone();
    let server = TileServer::start(move |_| Reply::ok(&served));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&server.base(), dir.path());
    let tile = source.tile(light(3, 5, 2)).expect("the tile");
    assert_eq!((tile.width, tile.height), (4, 2));
    assert_eq!(&tile.rgba[..4], [10, 20, 30, 255]);
    assert_eq!(tile.rgba.len(), 4 * 2 * 4);
    let asked = server.requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].path,
        "/ArcGIS/rest/services/Canvas/World_Light_Gray_Base/MapServer/tile/3/2/5"
    );
    let identity = format!("user-agent: {}", USER_AGENT.to_ascii_lowercase());
    assert!(asked[0].head.contains(&identity), "{}", asked[0].head);
    let kept = std::fs::read(source.path_for(light(3, 5, 2))).expect("the tile is kept");
    assert_eq!(kept, body);
}

#[test]
fn unit_a_jpeg_base_and_a_png_place_name_tile_both_decode() {
    let server = TileServer::start(|path| {
        if path.contains("_Base/") {
            Reply::ok(&jpeg([200, 200, 200]))
        } else {
            Reply::ok(&png([0, 0, 0]))
        }
    });
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&server.base(), dir.path());
    let [base, names] = TileLayer::for_shade(Shade::Dark);
    let tile = source.tile(TileKey::new(base, 1, 1, 0)).expect("the base");
    assert_eq!((tile.width, tile.height), (8, 8));
    assert!(
        tile.rgba[..3].iter().all(|&c| c.abs_diff(200) <= 2),
        "{:?}",
        &tile.rgba[..4]
    );
    let tile = source
        .tile(TileKey::new(names, 1, 1, 0))
        .expect("the place names");
    assert_eq!((tile.width, tile.height), (4, 2));
    let paths: Vec<String> = server
        .requests()
        .into_iter()
        .map(|seen| seen.path)
        .collect();
    assert!(paths[0].ends_with("/World_Dark_Gray_Base/MapServer/tile/1/0/1"));
    assert!(paths[1].ends_with("/World_Dark_Gray_Reference/MapServer/tile/1/0/1"));
}

#[test]
fn unit_a_tile_outside_the_map_asks_nothing() {
    let server = TileServer::start(|_| Reply::ok(&png([1, 2, 3])));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&server.base(), dir.path());
    for key in [light(17, 0, 0), light(2, 4, 0), light(2, 0, 4)] {
        assert_eq!(source.tile(key), Err(TileError::OutOfRange(key)));
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn unit_a_missing_tile_is_unavailable_and_not_kept() {
    let server = TileServer::start(|_| Reply::status(404));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&server.base(), dir.path());
    let Err(TileError::Unavailable(why)) = source.tile(light(2, 1, 1)) else {
        panic!("a 404 is no tile");
    };
    assert!(why.contains("404"), "{why}");
    assert!(!source.path_for(light(2, 1, 1)).exists());
}

#[test]
fn unit_an_answer_that_is_no_picture_is_refused_and_not_kept() {
    let server = TileServer::start(|_| Reply::ok(b"<html>Map data not yet available</html>"));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&server.base(), dir.path());
    let Err(TileError::Undecodable(why)) = source.tile(light(2, 1, 1)) else {
        panic!("a page is no tile");
    };
    assert!(why.contains("/MapServer/tile/2/1/1"), "{why}");
    assert!(!source.path_for(light(2, 1, 1)).exists());
}

#[test]
fn unit_a_tile_over_the_size_limit_is_refused() {
    let server = TileServer::start(|_| Reply::ok(&vec![0; 1024 * 1024 + 1]));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&server.base(), dir.path());
    assert!(matches!(
        source.tile(light(2, 1, 1)),
        Err(TileError::Unavailable(_))
    ));
    assert!(!source.path_for(light(2, 1, 1)).exists());
}

/// The address of a port nothing listens on.
pub(super) fn nowhere() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address");
    drop(listener);
    format!("http://{address}/ArcGIS/rest/services/Canvas")
}

#[test]
fn unit_offline_without_a_kept_copy_is_unavailable() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let source = tiles(&nowhere(), dir.path());
    assert!(matches!(
        source.tile(light(2, 1, 1)),
        Err(TileError::Unavailable(_))
    ));
}
