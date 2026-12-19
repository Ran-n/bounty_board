/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:07.602292
+ Revised: 	2026/12/16 03:56:15.280754
*/

//! A local HTTP server on 127.0.0.1 for the tests of the readers (feature `test-support`): each request is
//! answered by a handler that sees what was asked (so a test can answer by path or query, or count), and every
//! request is remembered. Nothing reaches the network.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::thread;
use std::time::Duration;

/// One request as the server read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The path and query, as sent: `/api/user/event/list?game_title_id=4&…`.
    pub target: String,
    /// The header lines, names in lower case: `user-agent: …`.
    pub headers: Vec<(String, String)>,
    /// The request's method (`GET`, `POST`, …).
    pub method: String,
    /// The request's body.
    pub body: Vec<u8>,
}

impl Seen {
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or_default()
    }

    /// The value of query parameter `name`, decoded (`+` is a space).
    pub fn param(&self, name: &str) -> Option<String> {
        let query = self.target.split_once('?')?.1;
        query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == name).then(|| decoded(value))
        })
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// `%XX` escapes and `+` turned back into what they stand for.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|hex| std::str::from_utf8(hex).ok());
        match (
            bytes[at],
            hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()),
        ) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// An answer: its status and body (JSON unless the test says otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    /// Headers sent besides the content type and length.
    pub headers: Vec<(String, String)>,
    /// How long the server waits before it answers (a slow server, to time a client out).
    pub pause: Duration,
}

impl Reply {
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self::bytes(status, body.into())
    }

    /// An answer whose body is any bytes (text that isn't UTF-8).
    pub fn bytes(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            body: body.into(),
            headers: Vec::new(),
            pause: Duration::ZERO,
        }
    }

    /// The same reply, sent only after `pause`.
    #[must_use]
    pub fn after(mut self, pause: Duration) -> Self {
        self.pause = pause;
        self
    }

    /// The same reply with one more header.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

type Handler = dyn Fn(&Seen) -> Reply + Send + Sync;

/// The server's port and what it serves; it listens from [`Gate::open`] on, and until then every connection to
/// its port is refused (a server that is down for a moment).
pub struct Gate {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
    handler: Arc<Handler>,
    opened: Once,
}

impl Gate {
    /// Starts listening on the gate's port; again does nothing.
    pub fn open(&self) {
        self.opened.call_once(|| {
            let listener =
                TcpListener::bind(("127.0.0.1", self.port)).expect("the server's port, free again");
            self.listen(listener);
        });
    }

    fn listen(&self, listener: TcpListener) {
        let (log, handler) = (Arc::clone(&self.seen), Arc::clone(&self.handler));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, handler) = (Arc::clone(&log), Arc::clone(&handler));
                thread::spawn(move || answer(stream, &*handler, &log));
            }
        });
    }
}

/// The server; it stops listening when the test ends (the process does).
pub struct Server {
    gate: Arc<Gate>,
}

impl Server {
    /// Serves every request with `handler`, each on its own thread.
    pub fn start(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on 127.0.0.1");
        let server = Self::on(&listener, handler);
        server
            .gate
            .opened
            .call_once(|| server.gate.listen(listener));
        server
    }

    /// A server that refuses every connection until its [`Gate`] opens, then serves as [`Server::start`] does.
    pub fn closed(handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on 127.0.0.1");
        Self::on(&listener, handler)
    }

    fn on(
        listener: &TcpListener,
        handler: impl Fn(&Seen) -> Reply + Send + Sync + 'static,
    ) -> Self {
        let gate = Gate {
            port: listener.local_addr().expect("the server's address").port(),
            seen: Arc::default(),
            handler: Arc::new(handler),
            opened: Once::new(),
        };
        Self {
            gate: Arc::new(gate),
        }
    }

    /// What opens the server, for a test to hand to whatever should open it.
    pub fn gate(&self) -> Arc<Gate> {
        Arc::clone(&self.gate)
    }

    /// `path` on this server.
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.gate.port)
    }

    pub fn requests(&self) -> Vec<Seen> {
        self.gate
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// How many requests asked for `path`.
    pub fn count(&self, path: &str) -> usize {
        self.requests()
            .iter()
            .filter(|seen| seen.path() == path)
            .count()
    }
}

fn answer(stream: TcpStream, handler: &Handler, log: &Mutex<Vec<Seen>>) {
    let mut reader = BufReader::new(stream.try_clone().expect("the connection"));
    let seen = read_request(&mut reader);
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(seen.clone());
    let reply = handler(&seen);
    thread::sleep(reply.pause);
    let extra: String = reply
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let head = format!(
        "HTTP/1.1 {} Status\r\ncontent-type: application/json\r\ncontent-length: {}\r\n{extra}connection: close\r\n\r\n",
        reply.status,
        reply.body.len()
    );
    let mut stream = stream;
    // the client may have given up already (a test about failures): what it no longer reads doesn't matter
    let _sent = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(&reply.body));
}

fn read_request(reader: &mut impl BufRead) -> Seen {
    let mut line = String::new();
    reader.read_line(&mut line).expect("the request line");
    let method = line.split(' ').next().unwrap_or_default().to_owned();
    let target = line.split(' ').nth(1).unwrap_or_default().to_owned();
    let mut headers = Vec::new();
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).expect("a header line") == 0 || header == "\r\n" {
            break;
        }
        let line = header.trim_end();
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        let (name, value) = (name.to_ascii_lowercase(), value.trim().to_owned());
        if name == "content-length" {
            length = value.parse().expect("a length");
        }
        headers.push((name, value));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("the request body");
    Seen {
        target,
        headers,
        method,
        body,
    }
}
