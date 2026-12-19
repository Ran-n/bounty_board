/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.610184
+ Revised: 	2026/12/15 20:31:37.637550
*/

//! A local stand-in for Telegram and the picture hosts: each request gets what the test's handler answers, each
//! connection on a thread of its own. It is also a proxy: a `CONNECT` is accepted and the request inside it
//! answered the same way, so a picture on any host (`http://x.test/...`) is served without leaving the computer.

use bounty_board_http::{Client, Route};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// One request: its path with the query, its header lines and its body.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub(super) target: String,
    pub(super) head: String,
    pub(super) body: Vec<u8>,
}

impl Seen {
    /// The value of a header (any case), as sent.
    pub(super) fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name)
                .then(|| value.trim().to_owned())
        })
    }

    /// The body read as JSON.
    pub(super) fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }

    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// What the stand-in answers: a status and a body.
pub(super) type Answer = (u16, Vec<u8>);

/// A JSON answer.
pub(super) fn json(status: u16, body: &serde_json::Value) -> Answer {
    (status, body.to_string().into_bytes())
}

type Handler = dyn Fn(&Seen) -> Answer + Send + Sync;

pub(super) struct Server {
    address: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    stopped: Arc<AtomicBool>,
}

impl Server {
    pub(super) fn start(handler: impl Fn(&Seen) -> Answer + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("the server's address");
        let (seen, stopped) = (Arc::default(), Arc::new(AtomicBool::new(false)));
        let handler: Arc<Handler> = Arc::new(handler);
        let (log, stop) = (Arc::clone(&seen), Arc::clone(&stopped));
        thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let (log, handler) = (Arc::clone(&log), Arc::clone(&handler));
                thread::spawn(move || serve(stream, &*handler, &log));
            }
        });
        Self {
            address,
            seen,
            stopped,
        }
    }

    /// `http://127.0.0.1:<port>`.
    pub(super) fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    /// A client whose every request goes through the stand-in as its proxy.
    pub(super) fn proxied(&self) -> Client {
        Client::new(&Route::Proxy(self.origin())).expect("a client")
    }

    pub(super) fn seen(&self) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The requests whose path ends with `method`.
    pub(super) fn calls(&self, method: &str) -> Vec<Seen> {
        self.seen()
            .into_iter()
            .filter(|s| s.target.ends_with(method))
            .collect()
    }
}

/// A client straight to the stand-in.
pub(super) fn direct() -> Client {
    Client::new(&Route::Direct).expect("a client")
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        // wakes the accepting thread so it sees the stop and ends
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_secs(1));
    }
}

fn serve(stream: TcpStream, handler: &Handler, log: &Mutex<Vec<Seen>>) {
    let Ok(reading) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reading);
    let mut stream = stream;
    let Some(seen) = read_request(&mut reader, &mut stream) else {
        return;
    };
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(seen.clone());
    let (status, body) = handler(&seen);
    let head = format!(
        "HTTP/1.1 {status} Status\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(&body));
}

/// The request, through a `CONNECT` tunnel when it came as a proxy's; `None` when the connection closed first.
fn read_request(reader: &mut BufReader<TcpStream>, stream: &mut TcpStream) -> Option<Seen> {
    let (mut line, mut head) = read_head(reader)?;
    if line.starts_with("CONNECT ") {
        stream
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .ok()?;
        (line, head) = read_head(reader)?;
    }
    let target = line.split(' ').nth(1).unwrap_or("/").to_owned();
    let mut seen = Seen {
        target,
        head,
        body: Vec::new(),
    };
    let length: usize = seen
        .header("content-length")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    seen.body = vec![0; length];
    reader.read_exact(&mut seen.body).ok()?;
    Some(seen)
}

/// A request's line and header lines; `None` when the connection closed first.
fn read_head(reader: &mut impl BufRead) -> Option<(String, String)> {
    let mut line = String::new();
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut head = String::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 || header == "\r\n" {
            break;
        }
        head.push_str(&header);
    }
    Some((line.trim_end().to_owned(), head))
}
