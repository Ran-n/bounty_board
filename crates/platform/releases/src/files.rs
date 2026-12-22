/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.969945
+ Revised: 	2026/12/22 15:53:24.995698
*/

//! A release's files over HTTP (`adapters/update_download.py`'s requests): redirects followed (GitHub sends its
//! downloads to its file host), reads tried again after a passing failure, 30 s to connect and 60 s of silence
//! at most. The proof itself (signature, checksum, size and time limits) is `model/update`'s.

use bounty_board_http::{Client, Request, Stream, Timeouts, safe_url};
use bounty_board_update::{
    Body, FetchError, Release, ReleaseFiles, UpdateDownloader, UpdateError, VerifiedDownloader,
    Watch,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use crate::forge::user_agent;

/// How long each step of a download may take: 30 s to connect or send, 60 s between bytes.
pub const TIMEOUTS: Timeouts = Timeouts {
    connect: Duration::from_secs(30),
    read: Duration::from_secs(60),
    write: Duration::from_secs(30),
};

/// The release's files, read through the app's one client.
pub struct HttpFiles {
    client: Client,
}

impl HttpFiles {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// The body's size as sent, when it is also what the reader gives (no compression on the way).
fn length(stream: &Stream) -> Option<u64> {
    let encoding = stream.header("content-encoding").unwrap_or("identity");
    // Exactly `identity`, as Python compared it: an encoding in other letters is not taken for none.
    if encoding.trim_matches([' ', '\t']) != "identity" {
        return None;
    }
    stream.header("content-length")?.trim().parse().ok()
}

impl ReleaseFiles for HttpFiles {
    fn open(&self, url: &str) -> Result<Body, FetchError> {
        let request = Request::get(url)
            .header("user-agent", user_agent())
            .header("accept", "application/octet-stream")
            .timeouts(TIMEOUTS)
            .follow_redirects()
            .limit(u64::MAX);
        let stream = self
            .client
            .open(&request)
            .map_err(|error| FetchError(error.to_string()))?;
        if !(200..300).contains(&stream.status()) {
            let status = bounty_board_http::status_line(stream.status());
            return Err(FetchError(format!("{}: {status}", safe_url(url))));
        }
        Ok(Body {
            length: length(&stream),
            reader: Box::new(stream.reader()),
        })
    }

    fn shown(&self, url: &str) -> String {
        safe_url(url)
    }
}

/// The `UpdateDownloader`: every build proven by `model/update` before it is kept.
pub struct HttpDownloader(VerifiedDownloader<HttpFiles>);

impl HttpDownloader {
    /// Downloads through `client`; a build must be signed by one of `keys` (hex public keys,
    /// `bounty_board_update::signature::release_keys()` in the app).
    pub fn new(client: Client, keys: Vec<String>) -> Self {
        Self(VerifiedDownloader::new(HttpFiles::new(client), keys))
    }

    /// The same with other limits on a download's size and time (tests).
    pub fn with_limits(self, bytes: u64, time: Duration) -> Self {
        Self(self.0.with_limits(bytes, time))
    }
}

impl UpdateDownloader for HttpDownloader {
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        self.0.download(release, target_dir, watch)
    }

    fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        self.0.recheck(version, program)
    }
}
