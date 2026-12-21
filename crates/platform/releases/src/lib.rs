/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.153120
+ Revised: 	2026/12/21 15:35:50.260570
*/

//! Where releases come from (`adapters/github_releases.py`, `adapters/update_download.py`): the GitHub and GitLab
//! release feeds ([`ForgeFeed`], both asked at once through `bounty_board_update::Forges`) and the download of a
//! release's files ([`HttpDownloader`], each build proven by `model/update` before it is kept), all through
//! `platform/http`'s one client.
//!
//! Log lines go to the `bounty_board::releases` target.

pub mod answer;
pub mod files;
pub mod forge;

#[cfg(test)]
mod tests;

pub use answer::Answer;
pub use files::{HttpDownloader, HttpFiles};
pub use forge::{
    ForgeFeed, GITHUB_URL, GITLAB_RELEASES_ENV, GITLAB_URL, RELEASES_ENV, address, parse_github,
    parse_gitlab, upcoming, user_agent,
};

use bounty_board_http::Client;
use bounty_board_update::Forges;

/// Both forges, GitHub first, at their addresses (or the ones [`RELEASES_ENV`] and [`GITLAB_RELEASES_ENV`] name).
pub fn forges(client: &Client) -> Forges {
    Forges::new(vec![
        Box::new(ForgeFeed::github(
            client.clone(),
            address(RELEASES_ENV, GITHUB_URL),
        )),
        Box::new(ForgeFeed::gitlab(
            client.clone(),
            address(GITLAB_RELEASES_ENV, GITLAB_URL),
        )),
    ])
}
