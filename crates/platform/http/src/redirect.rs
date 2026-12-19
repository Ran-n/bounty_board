/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:21:27.810142
+ Revised: 	2026/12/15 19:30:53.522193
*/

//! Redirects followed as httpx follows them (the Python app's `follow_redirects=True`): only the statuses that
//! name where to go, with a `Location`; any other answer, a 3xx without a `Location` included, is the answer, which
//! the callers then word by its status (`HTTP 302 Found`) as the Python app did.

use ureq::http::{Method, Uri, header};

use crate::request::Prepared;

/// The statuses a request that follows redirects goes on after, when the answer has a `Location` (httpx's
/// `has_redirect_location`): 300, 304, 305 and 306 are answers.
pub const REDIRECT_STATUSES: [u16; 5] = [301, 302, 303, 307, 308];

/// The request that follows an answer of `status` with `location` from `hop`, as httpx builds it; `None` when the
/// answer isn't a redirect to follow. An `Err` (a redirect that leads nowhere) when the `Location` can't be read
/// as an address (httpx's "Invalid URL in location header").
pub(crate) fn next(
    hop: &Prepared,
    status: u16,
    location: Option<&str>,
) -> Result<Option<Prepared>, ureq::Error> {
    let Some(location) = location.filter(|_| REDIRECT_STATUSES.contains(&status)) else {
        return Ok(None);
    };
    let uri: Uri = url::Url::parse(&hop.uri.to_string())
        .and_then(|base| base.join(location))
        .ok()
        .and_then(|target| target.as_str().parse().ok())
        .ok_or(ureq::Error::RedirectFailed)?;
    let method = method_after(&hop.method, status);
    let mut next = hop.clone();
    // the client's cookies and credentials are not carried to another address (ureq's rule before, stricter
    // than httpx's same-origin one; no request the app follows redirects for sends either)
    for name in [header::AUTHORIZATION, header::COOKIE, header::HOST] {
        next.headers.remove(name);
    }
    if method != hop.method && method == Method::GET {
        next.body.clear();
        next.headers.remove(header::CONTENT_LENGTH);
        next.headers.remove(header::TRANSFER_ENCODING);
    }
    next.method = method;
    next.uri = uri;
    Ok(Some(next))
}

/// The method after a redirect of `status` (httpx's `_redirect_method`): a 303 and a 302 become a GET (a HEAD
/// stays one), a POST answered with a 301 becomes a GET, a 307 and a 308 keep the method and the body.
pub(crate) fn method_after(method: &Method, status: u16) -> Method {
    let to_get = match status {
        302 | 303 => method != Method::HEAD,
        301 => method == Method::POST,
        _ => false,
    };
    if to_get { Method::GET } else { method.clone() }
}
