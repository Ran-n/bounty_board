/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.711264
+ Revised: 	2026/12/16 00:08:22.205816
*/

//! The tests of the release feeds and downloads, on a local server.

mod answer;
mod download;
mod download_proof;
mod github;
mod gitlab;
#[cfg(windows)]
mod partial;
mod release_world;
mod server;
mod short_body;

use bounty_board_http::{Client, Route};
use std::sync::{Arc, Mutex};

/// The app's client, straight out, waiting nowhere between tries.
fn client() -> Client {
    Client::new(&Route::Direct)
        .expect("a client")
        .with_pause(|_| {})
}

/// The same, recording each wait between tries, in seconds.
fn client_pausing() -> (Client, Arc<Mutex<Vec<f64>>>) {
    let pauses = Arc::new(Mutex::new(Vec::new()));
    let seen = pauses.clone();
    let client = client().with_pause(move |pause| seen.lock().unwrap().push(pause.as_secs_f64()));
    (client, pauses)
}
