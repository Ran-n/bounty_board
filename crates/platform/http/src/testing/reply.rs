/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.807920
+ Revised: 	2026/12/20 01:08:00.807920
*/

//! What the server answers.

use std::time::Duration;

/// How the body is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sending {
    /// With its length, whole.
    Whole,
    /// With this length declared, whatever the body's is, then the connection closed.
    Declaring(usize),
    /// In chunks, its length never said.
    Chunked,
    /// With its length, a byte at a time this far apart.
    Trickle(Duration),
    /// Not at all, nor the status: the connection is closed without an answer.
    Nothing,
}

/// An answer: a status, headers and a body, and how they are sent. No header is added but the length (or the
/// chunked encoding) and `connection: close`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    /// The header lines, as sent: a header need not be text.
    pub(super) headers: Vec<Vec<u8>>,
    /// How long the server waits before it answers (or hangs up).
    pub(super) pause: Duration,
    pub(super) sending: Sending,
}

impl Reply {
    pub fn new(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            body: body.as_ref().to_vec(),
            headers: Vec::new(),
            pause: Duration::ZERO,
            sending: Sending::Whole,
        }
    }

    /// An answer without a body.
    pub fn status(status: u16) -> Self {
        Self::new(status, "")
    }

    /// A 200 with `body`.
    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::new(200, body)
    }

    /// An HTML page.
    pub fn page(html: &str) -> Self {
        Self::ok(html).header("content-type", "text/html; charset=utf-8")
    }

    /// A JSON text, with its content type.
    pub fn json(status: u16, text: impl AsRef<[u8]>) -> Self {
        Self::new(status, text).header("content-type", "application/json")
    }

    /// A redirect to `location`.
    pub fn redirect(location: &str) -> Self {
        Self::status(302).header("location", location)
    }

    /// Says nothing for `time`, then hangs up.
    pub fn hang(time: Duration) -> Self {
        Self {
            sending: Sending::Nothing,
            ..Self::status(0).after(time)
        }
    }

    /// Hangs up at once, without an answer.
    pub fn dropped() -> Self {
        Self::hang(Duration::ZERO)
    }

    /// The same reply with another body.
    #[must_use]
    pub fn body(mut self, bytes: impl AsRef<[u8]>) -> Self {
        self.body = bytes.as_ref().to_vec();
        self
    }

    /// The same reply with one more header.
    #[must_use]
    pub fn header(self, name: &str, value: &str) -> Self {
        self.raw_header(format!("{name}: {value}"))
    }

    /// The same reply with one more header line, of any bytes.
    #[must_use]
    pub fn raw_header(mut self, line: impl AsRef<[u8]>) -> Self {
        self.headers.push(line.as_ref().to_vec());
        self
    }

    /// The same reply, sent only after `pause` (a slow server, to time a client out).
    #[must_use]
    pub fn after(mut self, pause: Duration) -> Self {
        self.pause = pause;
        self
    }

    /// The same reply, its body in chunks and its length never said.
    #[must_use]
    pub fn chunked(self) -> Self {
        self.sent(Sending::Chunked)
    }

    /// The same reply declaring a body of `length` bytes, whatever its own length: cut short when it is less.
    #[must_use]
    pub fn declaring(self, length: usize) -> Self {
        self.sent(Sending::Declaring(length))
    }

    /// The same reply, its body a byte at a time, `pause` apart.
    #[must_use]
    pub fn trickle(self, pause: Duration) -> Self {
        self.sent(Sending::Trickle(pause))
    }

    fn sent(mut self, sending: Sending) -> Self {
        self.sending = sending;
        self
    }
}
