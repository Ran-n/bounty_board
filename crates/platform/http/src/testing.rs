/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.773050
+ Revised: 	2026/12/20 01:08:00.773050
*/

//! The one local HTTP server on 127.0.0.1 the platform crates' tests ask instead of the real services (feature
//! `test-support`): nothing reaches the network.
//!
//! Each request is remembered ([`Server::requests`]) and answered by a handler that sees what was asked, each
//! connection on a thread of its own, so requests made side by side are answered side by side. The server is also
//! a proxy: a `CONNECT` is accepted and the request inside it answered the same way, so a page on any host
//! (`http://tickets.test/…`) is served without leaving the computer ([`Server::proxied`]). It stops listening when
//! dropped.

mod reply;
mod seen;
mod wire;

pub use reply::Reply;
pub use seen::Seen;
pub use wire::{read_request, write_reply};

use crate::{Client, Route};
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::Duration;

type Handler = dyn Fn(&Seen) -> Reply + Send + Sync;

/// The server's port and what it answers; it listens from [`Gate::open`] on, and until then every connection to
/// its port is refused (a server that is down for a moment).
pub struct Gate {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
    handler: Arc<Handler>,
    opened: Once,
    stopped: Arc<AtomicBool>,
}

impl Gate {
    /// Starts listening on the gate's port; again does nothing.
    pub fn open(&self) {
        self.opened.call_once(|| {
            let listener =
                TcpListener::bind(self.address()).expect("the server's port, free again");
            self.listen(listener);
        });
    }

    fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }

    fn listen(&self, listener: TcpListener) {
        let (log, handler) = (Arc::clone(&self.seen), Arc::clone(&self.handler));
        let stopped = Arc::clone(&self.stopped);
        thread::spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let (log, handler) = (Arc::clone(&log), Arc::clone(&handler));
                thread::spawn(move || serve(stream, &*handler, &log));
            }
        });
    }
}

/// The server; it stops listening when dropped.
pub struct Server {
    gate: Arc<Gate>,
}

impl Server {
    /// Answers every request with `handler`.
    pub fn start(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> Self {
        let listener = free_port();
        let server = Self::on(&listener, handler);
        let gate = &server.gate;
        gate.opened.call_once(|| gate.listen(listener));
        server
    }

    /// Answers each request with the next of `replies` ([`script`]).
    pub fn scripted(replies: Vec<Reply>) -> Self {
        Self::start(script(replies))
    }

    /// A server that refuses every connection until its [`Gate`] opens, then answers as [`Server::start`] does.
    pub fn closed(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> Self {
        Self::on(&free_port(), handler)
    }

    fn on(
        listener: &TcpListener,
        handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static,
    ) -> Self {
        let gate = Gate {
            port: port_of(listener),
            seen: Arc::default(),
            handler: Arc::new(handler),
            opened: Once::new(),
            stopped: Arc::default(),
        };
        Self {
            gate: Arc::new(gate),
        }
    }

    /// What opens a [`Server::closed`] one, for a test to hand to whatever should open it.
    pub fn gate(&self) -> Arc<Gate> {
        Arc::clone(&self.gate)
    }

    /// `http://127.0.0.1:<port>`.
    pub fn origin(&self) -> String {
        format!("http://{}", self.gate.address())
    }

    /// `path` on this server.
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.origin())
    }

    /// A client straight to the server, whose waits between tries take no time.
    pub fn client(&self) -> Client {
        direct()
    }

    /// The same client going through the server as its proxy, whatever host it asks.
    pub fn proxied(&self) -> Client {
        impatient(&Route::Proxy(self.origin()))
    }

    /// What was asked so far, in the order it came.
    pub fn requests(&self) -> Vec<Seen> {
        locked(&self.gate.seen).clone()
    }

    /// How many requests came.
    pub fn total(&self) -> usize {
        locked(&self.gate.seen).len()
    }

    /// The requests whose path ends with `ending` (the name of an API's method).
    pub fn calls(&self, ending: &str) -> Vec<Seen> {
        let mut calls = self.requests();
        calls.retain(|seen| seen.path().ends_with(ending));
        calls
    }

    /// How many requests asked for `path` (whatever their query).
    pub fn count(&self, path: &str) -> usize {
        locked(&self.gate.seen)
            .iter()
            .filter(|seen| seen.path() == path)
            .count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.gate.stopped.store(true, Ordering::SeqCst);
        if !self.gate.opened.is_completed() {
            return; // nothing listens
        }
        // wakes the accepting thread so it sees the stop and ends
        let _woken = TcpStream::connect_timeout(&self.gate.address(), Duration::from_secs(1));
    }
}

/// A handler giving each request the next of `replies`; a request after the last one is hung up on.
pub fn script(replies: Vec<Reply>) -> impl Fn(&Seen) -> Reply + Send + Sync + 'static {
    let left = Mutex::new(VecDeque::from(replies));
    move |_| locked(&left).pop_front().unwrap_or_else(Reply::dropped)
}

/// A direct client whose waits between tries take no time.
pub fn direct() -> Client {
    impatient(&Route::Direct)
}

fn impatient(route: &Route) -> Client {
    Client::new(route).expect("a client").with_pause(|_| {})
}

/// `path` at an address nothing listens on: a port taken and let go at once.
pub fn refused_url(path: &str) -> String {
    format!("http://127.0.0.1:{}{path}", port_of(&free_port()))
}

fn free_port() -> TcpListener {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port on 127.0.0.1")
}

fn port_of(listener: &TcpListener) -> u16 {
    listener.local_addr().expect("the server's address").port()
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(mut stream: TcpStream, handler: &Handler, log: &Mutex<Vec<Seen>>) {
    // nothing read: the client (or the stop's wake-up) hung up first
    let Ok(Some(seen)) = read_request(&mut stream) else {
        return;
    };
    locked(log).push(seen.clone());
    // the client may have given up already (a test about failures): what it no longer reads doesn't matter
    let _sent = write_reply(&mut stream, &handler(&seen));
}
