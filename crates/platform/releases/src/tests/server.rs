/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.554322
+ Revised: 	2026/12/20 01:11:58.889571
*/

//! The release server: the shared local server ([`bounty_board_http::testing`]) with canned replies by path, each
//! path's in turn and the last one repeated; a path without any is a 404.

use bounty_board_http::testing::{self, Reply};
use std::{
    collections::HashMap,
    ops::Deref,
    sync::{Arc, Mutex, PoisonError},
};

type Routes = Arc<Mutex<HashMap<String, Vec<Reply>>>>;

pub(crate) struct Server {
    server: testing::Server,
    routes: Routes,
}

impl Server {
    pub(crate) fn start() -> Self {
        let routes = Routes::default();
        let replies = Arc::clone(&routes);
        let server = testing::Server::start(move |seen| {
            let mut routes = replies.lock().unwrap_or_else(PoisonError::into_inner);
            match routes.get_mut(seen.path()) {
                Some(left) if left.len() > 1 => left.remove(0),
                Some(left) => left[0].clone(),
                None => Reply::status(404),
            }
        });
        Self { server, routes }
    }

    /// Answers `path` with `replies`, one per request, the last one repeated.
    pub(crate) fn route(&self, path: &str, replies: Vec<Reply>) -> &Self {
        assert!(!replies.is_empty(), "{path}: no reply to give");
        self.routes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_owned(), replies);
        self
    }
}

impl Deref for Server {
    type Target = testing::Server;

    fn deref(&self) -> &testing::Server {
        &self.server
    }
}
