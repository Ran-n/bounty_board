/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:23.310775
+ Revised: 	2026/12/15 15:26:50.294599
*/

//! A local stand-in for the sites: each request, by host and path, gets what the test's
//! handler answers, each connection on a thread of its own (so pages asked for side by side are). It is also a
//! proxy: a `CONNECT` is accepted and the request inside it answered the same way, so a picture on any host
//! (`http://img.test/...`) can be served without leaving the computer.

use bounty_board_http::{Client, Route};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// One request: the host it was for, its path with the query, and its header lines.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub(super) host: String,
    pub(super) target: String,
    pub(super) head: String,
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
}

/// What the stand-in answers.
pub(super) struct Answer {
    status: u16,
    body: Vec<u8>,
    trickle: Option<Duration>,
    cut_short: bool,
}

impl Answer {
    pub(super) fn status(status: u16) -> Self {
        Self {
            status,
            body: Vec::new(),
            trickle: None,
            cut_short: false,
        }
    }

    pub(super) fn body(mut self, bytes: &[u8]) -> Self {
        self.body = bytes.to_vec();
        self
    }

    /// The connection closed before the whole body it announces is sent.
    pub(super) fn cut_short(mut self) -> Self {
        self.cut_short = true;
        self
    }

    /// The body sent a byte at a time, `pause` apart.
    pub(super) fn trickle(mut self, pause: Duration) -> Self {
        self.trickle = Some(pause);
        self
    }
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

    /// A client straight to the stand-in, whose waits between tries take no time.
    pub(super) fn client(&self) -> Client {
        client(&Route::Direct)
    }

    /// A client whose every request goes through the stand-in as its proxy.
    pub(super) fn proxied(&self) -> Client {
        client(&Route::Proxy(self.origin()))
    }

    pub(super) fn seen(&self) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn client(route: &Route) -> Client {
    Client::new(route).expect("a client").with_pause(|_| {})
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
    let Some((mut line, mut head)) = read_head(&mut reader) else {
        return;
    };
    let mut stream = stream;
    if line.starts_with("CONNECT ") {
        if stream
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .is_err()
        {
            return;
        }
        let Some(inner) = read_head(&mut reader) else {
            return;
        };
        (line, head) = inner;
    }
    let target = line.split(' ').nth(1).unwrap_or("/").to_owned();
    let mut seen = Seen {
        host: String::new(),
        target,
        head,
    };
    let host = seen.header("host").unwrap_or_default();
    seen.host = host.split(':').next().unwrap_or_default().to_owned();
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(seen.clone());
    let answer = handler(&seen);
    let _ = write_answer(&mut stream, &answer);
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

fn write_answer(stream: &mut TcpStream, answer: &Answer) -> std::io::Result<()> {
    let mut text = format!(
        "HTTP/1.1 {} Status\r\ncontent-length: {}\r\nconnection: close\r\n",
        answer.status,
        answer.body.len() + usize::from(answer.cut_short) * 10
    );
    text.push_str("\r\n");
    stream.write_all(text.as_bytes())?;
    let Some(pause) = answer.trickle else {
        return stream.write_all(&answer.body);
    };
    for byte in &answer.body {
        thread::sleep(pause);
        stream.write_all(&[*byte])?;
        stream.flush()?;
    }
    Ok(())
}
