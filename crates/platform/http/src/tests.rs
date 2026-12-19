/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.203908
+ Revised: 	2026/12/15 19:25:15.652310
*/

//! The client against a local server on 127.0.0.1 and fake proxies: no test reaches the network. The waits
//! between tries are recorded, not slept, unless a test says otherwise.

mod answers;
mod decoding;
mod errors;
mod identity;
mod logs;
mod once;
mod page;
mod privacy;
mod proxy;
mod redirects;
mod retry;
mod server;
mod stops;
mod streams;

use std::{
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use crate::{Client, Route, Timeouts};

/// The waits a client was asked to make.
#[derive(Clone, Default)]
struct Pauses(Arc<Mutex<Vec<Duration>>>);

impl Pauses {
    fn taken(&self) -> Vec<Duration> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A direct client whose waits between tries are recorded instead of slept.
fn client() -> (Client, Pauses) {
    let pauses = Pauses::default();
    let record = pauses.clone();
    let client = Client::new(&Route::Direct)
        .expect("a direct client")
        .with_pause(move |pause| {
            record
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(pause)
        });
    (client, pauses)
}

/// Timeouts a hanging server outlasts.
const SHORT: Timeouts = Timeouts::all(Duration::from_millis(300));
/// Longer than [`SHORT`] by far.
const HANG: Duration = Duration::from_secs(3);

/// An address on 127.0.0.1 that nothing listens on (until a test binds it again).
fn refused_address() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.local_addr().expect("its address")
}
