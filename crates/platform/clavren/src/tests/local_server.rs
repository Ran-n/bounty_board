/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:44.777770
+ Revised: 	2026/12/15 15:10:44.777770
*/

//! A server on 127.0.0.1 that answers each connection with the next scripted reply, and keeps what it was sent.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

/// What the server does with one connection, after reading its request.
pub(super) enum Reply {
    /// The raw answer: status line, headers and body.
    Raw(Vec<u8>),
    /// Says nothing for this long, then closes.
    Hang(Duration),
}

impl Reply {
    /// An answer with `status`, `headers` (raw bytes: a header need not be text) and `body`.
    pub(super) fn answer(status: u16, headers: &[&[u8]], body: &[u8]) -> Self {
        let mut raw = format!(
            "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n",
            body.len()
        )
        .into_bytes();
        for header in headers {
            raw.extend_from_slice(header);
            raw.extend_from_slice(b"\r\n");
        }
        raw.extend_from_slice(b"\r\n");
        raw.extend_from_slice(body);
        Self::Raw(raw)
    }

    pub(super) fn json(status: u16, body: &str) -> Self {
        Self::answer(
            status,
            &[b"content-type: application/json"],
            body.as_bytes(),
        )
    }
}

/// One request as the server read it.
#[derive(Clone, Debug, Default)]
pub(super) struct Seen {
    pub(super) line: String,
    pub(super) head: String,
    pub(super) body: Vec<u8>,
}

pub(super) struct LocalServer {
    pub(super) address: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl LocalServer {
    pub(super) fn start(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("its address");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        thread::spawn(move || {
            for reply in replies {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let request =
                    read_request(&mut BufReader::new(stream.try_clone().expect("a clone")));
                record.lock().expect("seen").push(request);
                match reply {
                    Reply::Raw(raw) => drop(stream.write_all(&raw)),
                    Reply::Hang(wait) => thread::sleep(wait),
                }
            }
        });
        Self { address, seen }
    }

    pub(super) fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    pub(super) fn seen(&self) -> Vec<Seen> {
        self.seen.lock().expect("seen").clone()
    }
}

fn read_request(reader: &mut impl BufRead) -> Seen {
    let mut seen = Seen::default();
    reader.read_line(&mut seen.line).expect("the request line");
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("a header line");
        if line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().expect("a length");
        }
        seen.head.push_str(&line);
    }
    seen.body = vec![0; length];
    reader.read_exact(&mut seen.body).expect("the body");
    seen
}

/// An address nothing listens on.
pub(super) fn refused() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address");
    drop(listener);
    format!("http://{address}")
}
