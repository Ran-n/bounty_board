/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.575867
+ Revised: 	2026/12/15 19:25:14.921131
*/

//! What comes back: an answer read whole, or one whose body the caller reads.

use std::io::Read;
use ureq::{
    ResponseExt,
    http::{self, HeaderMap},
};

use std::fmt;

use crate::{Error, Reason, safe_url};

/// What both kinds of answer tell the retries.
pub(crate) trait Answered {
    fn status(&self) -> u16;
    fn header(&self, name: &str) -> Option<&str>;
}

/// The `charset` a `content-type` value declares: `text/html; charset="windows-1252"`.
fn charset(content_type: &str) -> Option<&str> {
    content_type.split(';').skip(1).find_map(|parameter| {
        let (name, value) = parameter.split_once('=')?;
        name.trim()
            .eq_ignore_ascii_case("charset")
            .then(|| value.trim().trim_matches('"'))
    })
}

/// The parts of an answer every kind shares.
struct Head {
    status: u16,
    headers: HeaderMap,
    url: String,
}

impl Head {
    fn of(answer: &http::Response<ureq::Body>) -> Self {
        Self {
            status: answer.status().as_u16(),
            headers: answer.headers().clone(),
            url: answer.get_uri().to_string(),
        }
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }
}

/// An answer read whole. Its `Debug` shows the status, the address without its secrets and the body's size.
pub struct Response {
    head: Head,
    body: Vec<u8>,
}

impl Response {
    pub(crate) fn read(
        mut answer: http::Response<ureq::Body>,
        limit: u64,
    ) -> Result<Self, ureq::Error> {
        let head = Head::of(&answer);
        let body = answer.body_mut().with_config().limit(limit).read_to_vec()?;
        Ok(Self { head, body })
    }

    pub fn status(&self) -> u16 {
        self.head.status
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.header(name)
    }

    /// The address answered from: the last one when redirects were followed.
    pub fn url(&self) -> &str {
        &self.head.url
    }

    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.body
    }

    /// The body as text, in the charset the answer's `content-type` declares (UTF-8 when it declares none or
    /// one that isn't known), as httpx reads it; a byte the charset can't read is shown as `�`.
    pub fn text(&self) -> String {
        let declared = self
            .header("content-type")
            .and_then(charset)
            .and_then(|label| encoding_rs::Encoding::for_label(label.as_bytes()));
        let (text, _) = declared
            .unwrap_or(encoding_rs::UTF_8)
            .decode_without_bom_handling(&self.body);
        text.into_owned()
    }

    /// The answer when its status is below 400, else an [`Error`] with the status.
    pub fn error_for_status(self) -> Result<Self, Error> {
        self.error_unless(|status| status < 400)
    }

    /// The answer when its status is 2xx, else an [`Error`] with the status: httpx's `raise_for_status`, which
    /// fails a 304 or a 3xx with nowhere to go too.
    pub fn error_unless_success(self) -> Result<Self, Error> {
        self.error_unless(|status| (200..300).contains(&status))
    }

    fn error_unless(self, usable: impl Fn(u16) -> bool) -> Result<Self, Error> {
        if !usable(self.head.status) {
            return Err(Error::new(&self.head.url, Reason::Status(self.head.status)));
        }
        Ok(self)
    }
}

impl Answered for Response {
    fn status(&self) -> u16 {
        self.head.status
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.head.header(name)
    }
}

/// An answer whose body is left for the caller to read (a download), within the request's limit.
pub struct Stream {
    head: Head,
    body: ureq::Body,
    limit: u64,
}

impl Stream {
    pub(crate) fn new(answer: http::Response<ureq::Body>, limit: u64) -> Self {
        Self {
            head: Head::of(&answer),
            body: answer.into_body(),
            limit,
        }
    }

    pub fn status(&self) -> u16 {
        self.head.status
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.header(name)
    }

    /// The address answered from: the last one when redirects were followed.
    pub fn url(&self) -> &str {
        &self.head.url
    }

    /// The body; reading past the limit fails with an error of the client's (see [`crate::one_line`]).
    pub fn reader(self) -> impl Read + Send + 'static {
        self.body.into_with_config().limit(self.limit).reader()
    }
}

impl Answered for Stream {
    fn status(&self) -> u16 {
        self.head.status
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.head.header(name)
    }
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.head.status)
            .field("url", &safe_url(&self.head.url))
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("status", &self.head.status)
            .field("url", &safe_url(&self.head.url))
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}
