/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.217525
+ Revised: 	2026/12/20 13:05:18.797614
*/

//! [`PictureReader`] over HTTP: a picture downloaded for the window to show, with the limits and checks of one that is
//! kept.

use crate::fetch::{Limits, fetch_picture};
use bounty_board_core::pictures::{PictureError, PictureReader};
use bounty_board_http::{Client, safe_url};

const TARGET: &str = "bounty_board::picture_files";

/// Reads pictures with `client`.
#[derive(Clone)]
pub struct HttpPictureReader {
    client: Client,
    limits: Limits,
}

impl HttpPictureReader {
    /// With the default [`Limits`].
    pub fn new(client: Client) -> Self {
        Self {
            client,
            limits: Limits::default(),
        }
    }
}

impl PictureReader for HttpPictureReader {
    fn read(&self, url: &str) -> Result<Vec<u8>, PictureError> {
        fetch_picture(&self.client, url, &self.limits).map_err(|error| {
            let shown = safe_url(url);
            tracing::warn!(target: TARGET, "picture {shown} not shown: {error}");
            PictureError(format!("{shown}: {error}"))
        })
    }
}
