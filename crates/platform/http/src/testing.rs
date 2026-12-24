/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.773050
+ Revised: 	2026/12/24 09:50:32.896768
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
use socket2::{Domain, Socket, Type};
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

/// How many callers may wait to be accepted, as the standard library's listener has it.
const BACKLOG: i32 = 128;

type Handler = dyn Fn(&Seen) -> Reply + Send + Sync;

/// The server's port and what it answers; it listens from [`Gate::open`] on, and until then every connection to
/// its port is refused (a server that is down for a moment). The port is held all along, so no other program or
/// test is given it meanwhile.
pub struct Gate {
    port: u16,
    held: Mutex<Option<Socket>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    handler: Arc<Handler>,
    opened: Once,
    stopped: Arc<AtomicBool>,
}

impl Gate {
    /// Starts listening on the gate's port; again does nothing.
    pub fn open(&self) {
        self.opened.call_once(|| {
            let socket = locked(&self.held).take().expect("the server's port, held");
            socket.listen(BACKLOG).expect("the server listening");
            self.listen(socket.into());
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
        let server = Self::closed(handler);
        server.gate.open();
        server
    }

    /// Answers each request with the next of `replies` ([`script`]).
    pub fn scripted(replies: Vec<Reply>) -> Self {
        Self::start(script(replies))
    }

    /// A server that refuses every connection until its [`Gate`] opens, then answers as [`Server::start`] does.
    pub fn closed(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> Self {
        let (socket, port) = held_port();
        let gate = Gate {
            port,
            held: Mutex::new(Some(socket)),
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

/// `path` at an address nothing listens on, for as long as the tests run: its port is held by a socket that never
/// listens, so it refuses callers and no other program can take it.
pub fn refused_url(path: &str) -> String {
    static HELD: OnceLock<(Socket, u16)> = OnceLock::new();
    let (_, port) = HELD.get_or_init(held_port);
    format!("http://127.0.0.1:{port}{path}")
}

/// A free port of 127.0.0.1, taken by a socket that doesn't listen yet: it refuses callers.
fn held_port() -> (Socket, u16) {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).expect("a socket");
    socket
        .bind(&SocketAddr::from((Ipv4Addr::LOCALHOST, 0)).into())
        .expect("a free port on 127.0.0.1");
    let address = socket.local_addr().expect("the held address");
    let port = address.as_socket().expect("an IP address").port();
    (socket, port)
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
