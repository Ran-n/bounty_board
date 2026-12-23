/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.660133
+ Revised: 	2026/12/15 19:25:15.232238
*/

//! Why a request gave no answer the caller can use.

use std::fmt;

use crate::safe::{safe_url, status_line};

/// A request that failed, with its address as [`safe_url`] shows it: `https://site.test/page?…: HTTP 503
/// Service Unavailable`.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{url}: {reason}")]
pub struct Error {
    url: String,
    reason: Reason,
}

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The server answered with this status (4xx or 5xx, or any outside 2xx), through
    /// [`crate::Response::error_for_status`] or [`crate::Response::error_unless_success`].
    Status(u16),
    /// No usable answer came: [`crate::one_line`] of the client's fault (a timeout, a refused connection, an
    /// answer over the limit, an address that can't be read, a proxy that can't be used).
    Transport(String),
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(status) => f.write_str(&status_line(*status)),
            Self::Transport(what) => f.write_str(what),
        }
    }
}

impl Error {
    pub(crate) fn new(url: &str, reason: Reason) -> Self {
        Self {
            url: safe_url(url),
            reason,
        }
    }

    /// The address, without its query, fragment and user info.
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn reason(&self) -> &Reason {
        &self.reason
    }

    /// The status the server answered with, when it answered.
    pub fn status(&self) -> Option<u16> {
        match self.reason {
            Reason::Status(status) => Some(status),
            Reason::Transport(_) => None,
        }
    }

    /// Whether the page is gone (HTTP 404): removed, or moved.
    pub fn is_missing(&self) -> bool {
        self.status() == Some(404)
    }
}
