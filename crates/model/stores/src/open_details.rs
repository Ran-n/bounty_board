/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:14.335660
+ Revised: 	2026/12/20 15:29:14.335660
*/

//! Which store events have their details open, and how far (the Python `ui/views/store_details.py`): kept between runs
//! with the Stores tab's filters and shared with the Map tab's store panel.

use bounty_board_settings::view_state::StoreFilters;

/// Open details remembered at most (the latest opened), so the saved list stays small.
pub const MAX_OPEN: usize = 200;

/// Whether the first step ("Details") is open.
pub fn is_open(filters: &StoreFilters, event_id: i64) -> bool {
    filters.open_details.contains(&event_id)
}

/// Whether the second step ("More details") is open too.
pub fn shows_more(filters: &StoreFilters, event_id: i64) -> bool {
    is_open(filters, event_id) && filters.more_details.contains(&event_id)
}

/// Open the details at their first step.
pub fn open(filters: &mut StoreFilters, event_id: i64) {
    add_latest(&mut filters.open_details, event_id);
    hide_more(filters, event_id);
}

/// Close the details altogether.
pub fn close(filters: &mut StoreFilters, event_id: i64) {
    filters.open_details.retain(|id| *id != event_id);
    hide_more(filters, event_id);
}

/// Open the second step.
pub fn show_more(filters: &mut StoreFilters, event_id: i64) {
    add_latest(&mut filters.more_details, event_id);
}

/// Close the second step.
pub fn hide_more(filters: &mut StoreFilters, event_id: i64) {
    filters.more_details.retain(|id| *id != event_id);
}

/// `event_id` at the end of `ids` unless it is there already, the oldest going past [`MAX_OPEN`].
fn add_latest(ids: &mut Vec<i64>, event_id: i64) {
    if !ids.contains(&event_id) {
        ids.push(event_id);
    }
    let extra = ids.len().saturating_sub(MAX_OPEN);
    ids.drain(..extra);
}
