/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.117435
+ Revised: 	2026/12/20 02:48:12.117435
*/

//! Adding a store to the favourites or taking it out: from its cards and from Settings.

use crate::{
    messages,
    settings::{Saved, refusal_text},
};
use bounty_board_settings::SettingsLocked;
use gpui::App;

const TARGET: &str = "bounty_board::settings";

/// Run `toggle` (the store events' own `toggle_favourite`) for the store `store_id`; a refusal is shown, and the
/// star stays as it was.
pub fn toggle_favourite_store(
    store_id: i64,
    toggle: impl FnOnce(i64) -> Result<bool, SettingsLocked>,
    cx: &mut App,
) -> Saved {
    match toggle(store_id) {
        Ok(_) => Saved::Yes,
        Err(refused) => {
            tracing::error!(target: TARGET, "toggling favourite store {store_id} failed: {refused}");
            messages::error(refusal_text(refused), cx);
            Saved::No
        }
    }
}
