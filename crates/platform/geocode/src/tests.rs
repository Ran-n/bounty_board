/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:08.149055
+ Revised: 	2026/12/20 01:11:34.368257
*/

//! The ported Python tests of the geocoder (`tests/adapters/test_nominatim.py`, `test_nominatim_privacy.py`), case
//! by case against a local Nominatim on 127.0.0.1, plus the golden of the fallback queries.

mod goldens;
mod nominatim;
mod privacy;

use crate::NominatimGeocoder;
use bounty_board_http::testing::{Reply, Seen, Server};
use std::time::Duration;

const PATH: &str = "/search";

/// A geocoder asking a local Nominatim answering with `handler`, with no interval between requests.
fn geocoder(
    handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static,
) -> (NominatimGeocoder, Server) {
    let server = Server::start(handler);
    let geocoder = NominatimGeocoder::new(server.client())
        .at(&server.url(PATH))
        .with_min_interval(Duration::ZERO);
    (geocoder, server)
}
