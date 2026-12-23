/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:06.776729
+ Revised: 	2026/12/15 15:07:06.776729
*/

//! How the TCG+ readers fetch a page: the app's one HTTP client (`platform/http`), its failures turned into the
//! failure kinds every source reports (a 404 is [`SourceError::Missing`], anything else
//! [`SourceError::Unreachable`]), with the address shown without its query, which can hold the user's home.

use bounty_board_core::failures::SourceError;
use bounty_board_http::Client;

/// Reads a page's text.
pub trait PageReader: Send + Sync {
    fn fetch(&self, url: &str) -> Result<String, SourceError>;
}

impl PageReader for Client {
    fn fetch(&self, url: &str) -> Result<String, SourceError> {
        self.fetch_text(url).map_err(|error| {
            if error.is_missing() {
                SourceError::Missing(error.to_string())
            } else {
                SourceError::Unreachable(error.to_string())
            }
        })
    }
}
