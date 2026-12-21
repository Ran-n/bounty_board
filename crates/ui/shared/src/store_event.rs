/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:16.658653
+ Revised: 	2026/12/20 15:29:16.658653
*/

//! A store event's card, the parts the Stores tab and the Map tab's store panel share: entering its players
//! ([`EntryActions`]), its TCG+ page inside the card ([`EventDetails`]), its badges and the store's favourite button.
//! Each tab holds one of each entity, made with its window, and draws their parts in its own cards:
//!
//! ```ignore
//! store_badges(&self.details, &view.event, cx)                               // fee, players in, lottery
//! self.entries.update(cx, |entries, cx| entries.row(view, now, cx))          // the players' chips
//! self.details.update(cx, |details, cx| details.button(view, cx))            // "Details"
//! let habits = self.entries.update(cx, |entries, cx| entries.habits(view, cx));
//! self.details.update(cx, |details, cx| details.panel(view, habits, cx))     // what it opens
//! ```
//!
//! What they need of the model is in [`Services`]; one is made for the whole window, so both tabs share the pages read
//! and how many are read at once. The tab reads [`EntryData::signed_in_players`] in its own loader and hands it to
//! [`EntryActions::apply`], calls [`EventDetails::load_open`] and [`EventDetails::load_counts`] for the events it shows
//! whenever it has read them, and reads its data again on [`EntryAsk::Reread`].

mod bits;
mod details;
mod details_drawn;
mod details_parts;
mod entries;
mod entries_drawn;
mod habits;
mod questions;
mod questions_drawn;
mod requests;
mod services;
#[cfg(feature = "test-driver")]
mod told;

pub use bits::{favourite_store_button, store_badges};
pub use details::EventDetails;
pub use details_parts::LABEL_WIDTH;
pub use entries::{EntryActions, EntryAsk};
pub use services::{EntryData, FromModel, MAX_READING, Services};

use bounty_board_check::StoreEventView;
use bounty_board_stores::Listed;
use jiff::Timestamp;

const TARGET: &str = "bounty_board::store_event";

/// `view` as the model's rules take it.
fn listed(view: &StoreEventView, now: Timestamp) -> Listed<'_> {
    Listed {
        event: &view.event,
        removed_at: view.removed_at,
        now,
    }
}
