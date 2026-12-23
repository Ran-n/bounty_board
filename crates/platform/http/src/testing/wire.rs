/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.875145
+ Revised: 	2026/12/20 01:08:00.875145
*/

//! Requests read and answers written on a connection.

use super::reply::Sending;
use super::{Reply, Seen};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::thread;

/// The size of a chunk of a [`Reply::chunked`] body.
const CHUNK: usize = 1000;

/// The request on `stream`, through a `CONNECT` tunnel when it came as a proxy's; `None` when the connection
/// closed before one.
pub fn read_request(stream: &mut TcpStream) -> io::Result<Option<Seen>> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let Some(mut seen) = read_head(&mut reader)? else {
        return Ok(None);
    };
    if seen.method == "CONNECT" {
        stream.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
        let Some(inner) = read_head(&mut reader)? else {
            return Ok(None);
        };
        seen = inner;
    }
    let length = seen.header("content-length").map_or(Ok(0), str::parse);
    seen.body = vec![0; length.map_err(io::Error::other)?];
    reader.read_exact(&mut seen.body)?;
    Ok(Some(seen))
}

/// A request without its body; `None` when the connection closed first.
fn read_head(reader: &mut impl BufRead) -> io::Result<Option<Seen>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut head = String::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        head.push_str(&header);
    }
    let mut words = line.split_whitespace().map(str::to_owned);
    let mut seen = Seen {
        method: words.next().unwrap_or_default(),
        target: words.next().unwrap_or_default(),
        head,
        ..Seen::default()
    };
    let host = seen.header("host").unwrap_or_default();
    seen.host = host.split(':').next().unwrap_or_default().to_owned();
    Ok(Some(seen))
}

/// Answers `reply` on `stream`, as it says it is sent.
pub fn write_reply(stream: &mut TcpStream, reply: &Reply) -> io::Result<()> {
    thread::sleep(reply.pause);
    let length = match reply.sending {
        Sending::Nothing => return Ok(()),
        Sending::Chunked => "transfer-encoding: chunked".to_owned(),
        Sending::Declaring(length) => format!("content-length: {length}"),
        Sending::Whole | Sending::Trickle(_) => format!("content-length: {}", reply.body.len()),
    };
    let mut head = format!("HTTP/1.1 {} Status\r\n{length}\r\n", reply.status).into_bytes();
    for line in &reply.headers {
        head.extend_from_slice(line);
        head.extend_from_slice(b"\r\n");
    }
    head.extend_from_slice(b"connection: close\r\n\r\n");
    stream.write_all(&head)?;
    match reply.sending {
        Sending::Chunked => stream.write_all(&chunks(&reply.body)),
        Sending::Trickle(pause) => reply.body.iter().try_for_each(|byte| {
            thread::sleep(pause);
            stream.write_all(&[*byte])
        }),
        _ => stream.write_all(&reply.body),
    }
}

fn chunks(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for piece in body.chunks(CHUNK) {
        out.extend_from_slice(format!("{:x}\r\n", piece.len()).as_bytes());
        out.extend_from_slice(piece);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"0\r\n\r\n");
    out
}
