/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.103883
+ Revised: 	2026/12/15 12:07:53.103883
*/

//! A local HTTP server that answers each connection with the next scripted reply, and remembers what it was
//! asked.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

/// What the server does with one connection, after reading its request.
pub(super) enum Reply {
    Answer {
        status: u16,
        headers: Vec<(&'static str, String)>,
        body: Vec<u8>,
    },
    /// Says nothing for this long, then closes.
    Hang(Duration),
    /// Closes at once, without an answer.
    Drop,
}

impl Reply {
    pub(super) fn status(status: u16) -> Self {
        Self::Answer {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub(super) fn text(status: u16, body: &str) -> Self {
        Self::status(status).body(body.as_bytes())
    }

    pub(super) fn body(mut self, bytes: &[u8]) -> Self {
        if let Self::Answer { body, .. } = &mut self {
            *body = bytes.to_vec();
        }
        self
    }

    pub(super) fn header(mut self, name: &'static str, value: &str) -> Self {
        if let Self::Answer { headers, .. } = &mut self {
            headers.push((name, value.to_owned()));
        }
        self
    }
}

/// One request as the server read it: the request line and the header lines.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub(super) line: String,
    pub(super) head: String,
}

pub(super) struct Server {
    address: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    pub(super) fn start(replies: Vec<Reply>) -> Self {
        Self::on(
            TcpListener::bind("127.0.0.1:0").expect("a free port"),
            replies,
        )
    }

    /// Serves `replies` on `listener`, one connection each, then stops listening.
    pub(super) fn on(listener: TcpListener, replies: Vec<Reply>) -> Self {
        let address = listener.local_addr().expect("the server's address");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        thread::spawn(move || {
            for reply in replies {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                let log = Arc::clone(&log);
                thread::spawn(move || answer(stream, reply, &log));
            }
        });
        Self { address, seen }
    }

    pub(super) fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    pub(super) fn requests(&self) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn count(&self) -> usize {
        self.requests().len()
    }
}

fn answer(stream: TcpStream, reply: Reply, log: &Mutex<Vec<Seen>>) {
    let mut reader = BufReader::new(stream.try_clone().expect("the connection"));
    let seen = read_request(&mut reader);
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(seen);
    match reply {
        Reply::Answer {
            status,
            headers,
            body,
        } => write_answer(stream, status, &headers, &body),
        Reply::Hang(time) => thread::sleep(time),
        Reply::Drop => {}
    }
}

/// Reads a request's line, headers and body (by its `content-length`).
pub(super) fn read_request(reader: &mut impl BufRead) -> Seen {
    let mut line = String::new();
    reader.read_line(&mut line).expect("the request line");
    let mut head = String::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).expect("a header line") == 0 || header == "\r\n" {
            break;
        }
        head.push_str(&header);
    }
    let length = head
        .lines()
        .find_map(|header| {
            header
                .to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(str::to_owned)
        })
        .map_or(0, |length| length.trim().parse().expect("a length"));
    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("the request body");
    Seen {
        line: line.trim_end().to_owned(),
        head,
    }
}

pub(super) fn write_answer(
    mut stream: TcpStream,
    status: u16,
    headers: &[(&'static str, String)],
    body: &[u8],
) {
    let mut answer = format!(
        "HTTP/1.1 {status} Status\r\ncontent-length: {}\r\nconnection: close\r\n",
        body.len()
    );
    for (name, value) in headers {
        answer.push_str(&format!("{name}: {value}\r\n"));
    }
    answer.push_str("\r\n");
    stream
        .write_all(answer.as_bytes())
        .expect("the answer's head");
    stream.write_all(body).expect("the answer's body");
}
