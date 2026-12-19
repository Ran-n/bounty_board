/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:08.149055
+ Revised: 	2026/12/15 16:19:27.545367
*/

//! The ported Python tests of the geocoder (`tests/adapters/test_nominatim.py`, `test_nominatim_privacy.py`), case
//! by case against a local Nominatim on 127.0.0.1, plus the golden of the fallback queries.

mod goldens;
mod nominatim;
mod privacy;

use crate::NominatimGeocoder;
use bounty_board_http::Route;
use bounty_board_tcg_plus::test_server::{Reply, Seen, Server};
use std::time::Duration;

const PATH: &str = "/search";

/// A geocoder asking a local Nominatim answering with `handler`, with no interval between requests.
fn geocoder(
    handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static,
) -> (NominatimGeocoder, Server) {
    let server = Server::start(handler);
    let geocoder = NominatimGeocoder::new(&Route::Direct)
        .expect("a direct client")
        .at(&server.url(PATH))
        .with_min_interval(Duration::ZERO);
    (geocoder, server)
}
