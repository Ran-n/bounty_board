/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.740771
+ Revised: 	2026/12/15 19:25:14.762861
*/

//! What a request asks for and what comes back.

use std::time::Duration;

use ureq::http::{self, HeaderMap, HeaderName, HeaderValue, Uri};

use crate::{Error, Reason, safe::one_line, safe_url};

/// The largest answer body read unless a request sets its own: far above any page or API answer the app reads.
pub const DEFAULT_LIMIT: u64 = 16 * 1024 * 1024;

/// The methods the app sends. Only [`Method::Get`] and [`Method::Head`] are reads, tried again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub(crate) fn is_read(self) -> bool {
        matches!(self, Self::Get | Self::Head)
    }

    fn as_http(self) -> http::Method {
        match self {
            Self::Get => http::Method::GET,
            Self::Head => http::Method::HEAD,
            Self::Post => http::Method::POST,
            Self::Put => http::Method::PUT,
            Self::Patch => http::Method::PATCH,
            Self::Delete => http::Method::DELETE,
        }
    }
}

/// How long each step of a request may take, as httpx's `timeout=`: none of them is a limit on the whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeouts {
    /// To connect (the proxy and TLS included).
    pub connect: Duration,
    /// The longest wait for the next bytes of the answer.
    pub read: Duration,
    /// The longest wait to send the next bytes of the request.
    pub write: Duration,
}

impl Timeouts {
    /// The same limit for every step (httpx's `timeout=30`).
    pub const fn all(limit: Duration) -> Self {
        Self {
            connect: limit,
            read: limit,
            write: limit,
        }
    }
}

impl Default for Timeouts {
    /// Five seconds, httpx's default, for a request that names none.
    fn default() -> Self {
        Self::all(Duration::from_secs(5))
    }
}

/// One request: built with [`Request::new`] or [`Request::get`] and the methods after it. Its `Debug` shows the
/// address without its secrets and the headers' names only (a token travels in one).
#[derive(Clone)]
pub struct Request {
    pub(crate) method: Method,
    url: String,
    headers: Vec<(&'static str, String)>,
    pub(crate) body: Vec<u8>,
    pub(crate) timeouts: Timeouts,
    pub(crate) follow_redirects: bool,
    pub(crate) once: bool,
    pub(crate) limit: u64,
}

impl Request {
    pub fn new(method: Method, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: Vec::new(),
            body: Vec::new(),
            timeouts: Timeouts::default(),
            follow_redirects: false,
            once: false,
            limit: DEFAULT_LIMIT,
        }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self::new(Method::Get, url)
    }

    /// Adds a header (any case: `X-Accept-Version`); a `user-agent` one replaces the client's
    /// [`crate::USER_AGENT`]. A name or value that can't be sent fails the request before it leaves.
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    /// The body, with its `content-type` (JSON, a form, multipart: the caller encodes it).
    pub fn body(self, content_type: &str, bytes: impl Into<Vec<u8>>) -> Self {
        let mut this = self.header("content-type", content_type);
        this.body = bytes.into();
        this
    }

    pub fn timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Follows redirects as httpx does (see [`crate::REDIRECT_STATUSES`], at most [`crate::MAX_REDIRECTS`]);
    /// without it a 3xx is the answer, as with httpx.
    pub fn follow_redirects(mut self) -> Self {
        self.follow_redirects = true;
        self
    }

    /// Sends the request once, even a read: no second try after a passing failure, the answer or error of the
    /// one try is what comes back (a picture download, which the Python app asked for once with a plain
    /// `client.stream`).
    pub fn once(mut self) -> Self {
        self.once = true;
        self
    }

    /// The largest body the answer may have, in bytes; a larger one fails the request.
    pub fn limit(mut self, bytes: u64) -> Self {
        self.limit = bytes;
        self
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// The address and headers checked once, so every try is built the same way without failing.
    pub(crate) fn prepare(&self) -> Result<Prepared, Error> {
        let refused =
            |fault: ureq::Error| Error::new(&self.url, Reason::Transport(one_line(&fault)));
        let uri: Uri = self
            .url
            .parse()
            .map_err(|_| refused(ureq::Error::BadUri(String::new())))?;
        let mut headers = HeaderMap::new();
        for (name, value) in &self.headers {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|error| refused(ureq::Error::Http(error.into())))?;
            let value = HeaderValue::from_str(value)
                .map_err(|error| refused(ureq::Error::Http(error.into())))?;
            headers.append(name, value);
        }
        Ok(Prepared {
            method: self.method.as_http(),
            uri,
            headers,
            body: self.body.clone(),
        })
    }
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| *name).collect();
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("url", &safe_url(&self.url))
            .field("headers", &names)
            .field("body_bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// One try's request: the method, address and headers checked, and the body; a redirect followed is the next
/// one.
#[derive(Clone)]
pub(crate) struct Prepared {
    pub(crate) method: http::Method,
    pub(crate) uri: Uri,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Vec<u8>,
}

impl Prepared {
    pub(crate) fn build(&self) -> http::Request<Vec<u8>> {
        let mut built = http::Request::new(self.body.clone());
        *built.method_mut() = self.method.clone();
        *built.uri_mut() = self.uri.clone();
        *built.headers_mut() = self.headers.clone();
        built
    }
}
