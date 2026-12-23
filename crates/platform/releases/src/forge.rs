/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.049190
+ Revised: 	2026/12/23 07:59:07.637072
*/

//! The two forges' latest-release feeds: GitHub's `/releases/latest` (which leaves out drafts and pre-releases)
//! and GitLab's `/releases/permalink/latest` (answered with a redirect to the numbered release; one still upcoming,
//! GitLab's stand-in for a draft, is not offered). GitHub refuses
//! requests without a User-Agent and allows 60 unauthenticated calls an hour per address, far more than one check
//! a day. A request carries only the address, `Accept` and the app's name and version: nothing about the user.

use crate::answer::{Answer, Unreadable, field, items, json, version};
use bounty_board_core::{
    SourceError,
    python::{json::python_str, values::Unreadable as Refused},
};
use bounty_board_http::{Client, Request, Response, Timeouts, VERSION, safe_url};
use bounty_board_update::{Release, ReleaseFeed, names::Build};
use serde_json::Value;
use std::{ffi::OsString, time::Duration};

const TARGET: &str = "bounty_board::releases";
/// GitHub's latest release of the app.
pub const GITHUB_URL: &str = "https://api.github.com/repos/Ran-n/bounty_board/releases/latest";
/// GitLab's latest release of the app.
pub const GITLAB_URL: &str =
    "https://gitlab.com/api/v4/projects/Ran-n%2Fbounty_board/releases/permalink/latest";
/// Replaces [`GITHUB_URL`] (tests and the packaged-build check serve a release of their own), as in 0.x.
pub const RELEASES_ENV: &str = "BOUNTY_BOARD_RELEASES_URL";
/// Replaces [`GITLAB_URL`] the same way.
pub const GITLAB_RELEASES_ENV: &str = "BOUNTY_BOARD_GITLAB_RELEASES_URL";
/// How long each step of a check may take.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// A release's JSON is a few kilobytes; an answer past this is not one.
pub const MAX_ANSWER: u64 = 1024 * 1024;

/// The User-Agent the forges see: the app and its version, nothing more.
pub fn user_agent() -> String {
    format!("bounty_board/{VERSION}")
}

/// The address in `variable`, or `default` when it isn't set or is empty (Python's `os.environ.get(...) or
/// default`).
pub fn address(variable: &str, default: &str) -> String {
    chosen_address(variable, std::env::var_os(variable), default)
}

/// [`address`] for the value `variable` holds; a value that isn't Unicode is logged and `default` used.
pub fn chosen_address(variable: &str, value: Option<OsString>, default: &str) -> String {
    match value.map(OsString::into_string) {
        Some(Ok(address)) if !address.is_empty() => address,
        Some(Err(_)) => {
            tracing::warn!(target: TARGET, "{variable} is not Unicode: using {default}");
            default.to_owned()
        }
        _ => default.to_owned(),
    }
}

/// Which forge, and how its answer reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    GitHub,
    GitLab,
}

/// One forge's feed of the latest release.
pub struct ForgeFeed {
    client: Client,
    url: String,
    kind: Kind,
    build: Build,
}

impl ForgeFeed {
    /// GitHub's feed at `url` ([`GITHUB_URL`] normally).
    pub fn github(client: Client, url: impl Into<String>) -> Self {
        Self {
            client,
            url: url.into(),
            kind: Kind::GitHub,
            build: Build::Portable,
        }
    }

    /// GitLab's feed at `url` ([`GITLAB_URL`] normally).
    pub fn gitlab(client: Client, url: impl Into<String>) -> Self {
        Self {
            client,
            url: url.into(),
            kind: Kind::GitLab,
            build: Build::Portable,
        }
    }

    /// The same, offering `build`'s files of each release (an installed copy takes the setup).
    pub fn with_build(mut self, build: Build) -> Self {
        self.build = build;
        self
    }

    fn request(&self) -> Request {
        let accept = match self.kind {
            Kind::GitHub => "application/vnd.github+json",
            Kind::GitLab => "application/json",
        };
        let request = Request::get(&self.url)
            .header("accept", accept)
            .header("user-agent", user_agent())
            .timeouts(Timeouts::all(TIMEOUT))
            .limit(MAX_ANSWER);
        // GitLab answers the permalink with a redirect to the numbered release.
        match self.kind {
            Kind::GitHub => request,
            Kind::GitLab => request.follow_redirects(),
        }
    }

    /// The answer in `body`; one GitLab marks upcoming (dated in the future, as a release not yet published is)
    /// counts as no release there.
    fn parse(&self, body: &[u8]) -> Result<Answer, SourceError> {
        let where_ = safe_url(&self.url);
        let unreadable =
            |why: Unreadable| SourceError::Layout(format!("{where_}: unexpected answer ({why})"));
        let value = json(body).map_err(unreadable)?;
        match self.kind {
            Kind::GitHub => parse_github(&value).map_err(unreadable),
            Kind::GitLab => {
                let answer = parse_gitlab(&value).map_err(unreadable)?;
                if upcoming(&value) {
                    return Err(SourceError::Missing(format!(
                        "{where_}: the latest release, {}, is upcoming: not published yet",
                        answer.version
                    )));
                }
                Ok(answer)
            }
        }
    }
}

/// Whether GitLab marks the release `value` upcoming (`upcoming_release`, true while its `released_at` is still to
/// come): the release workflow's draft, which the app must not offer.
pub fn upcoming(value: &Value) -> bool {
    value.get("upcoming_release") == Some(&Value::Bool(true))
}

impl ReleaseFeed for ForgeFeed {
    fn name(&self) -> &'static str {
        match self.kind {
            Kind::GitHub => "GitHub",
            Kind::GitLab => "GitLab",
        }
    }

    fn latest(&self) -> Result<Release, SourceError> {
        let response = self
            .client
            .send(&self.request())
            .and_then(Response::error_unless_success)
            .map_err(|error| SourceError::Unreachable(error.to_string()))?;
        let answer = self.parse(response.bytes())?;
        let release = answer.release(self.build);
        tracing::debug!(target: TARGET, "{}: latest release {} (build: {})", self.name(), release.version, release.binary_url.is_some());
        Ok(release)
    }
}

/// GitHub's answer: `tag_name`, `html_url`, and `assets[]` of `name` and `browser_download_url`.
pub fn parse_github(value: &Value) -> Result<Answer, Unreadable> {
    let version = version(field(value, "tag_name")?)?;
    let page = python_str(field(value, "html_url")?);
    let listed = items(value.get("assets"))?;
    let assets = assets(&listed, &["browser_download_url"])?;
    Ok(Answer {
        version,
        page,
        assets,
    })
}

/// GitLab's answer: `tag_name`, `_links.self`, and `assets.links[]` of `name` and `direct_asset_url` (else
/// `url`).
pub fn parse_gitlab(value: &Value) -> Result<Answer, Unreadable> {
    let version = version(field(value, "tag_name")?)?;
    let page = python_str(field(field(value, "_links")?, "self")?);
    let listed = items(Some(field(field(value, "assets")?, "links")?))?;
    let assets = assets(&listed, &["direct_asset_url", "url"])?;
    Ok(Answer {
        version,
        page,
        assets,
    })
}

/// Each listed asset that is an object, as `(name, address)`: the first of `urls` it has is its address. One
/// without a name or an address can't be read.
fn assets(listed: &[&Value], urls: &[&str]) -> Result<Vec<(String, String)>, Unreadable> {
    listed
        .iter()
        .filter(|asset| asset.is_object())
        .map(|asset| {
            let name = python_str(field(asset, "name")?);
            let url = urls
                .iter()
                .find_map(|url| field(asset, url).ok())
                .ok_or_else(|| Refused::key(urls[0]).name_and_text())?;
            Ok((name, python_str(url)))
        })
        .collect()
}
