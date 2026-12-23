/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:58:16.902002
+ Revised: 	2026/12/21 02:58:16.902002
*/

//! How a card's badges are drawn: what each says and is about is `bounty_board_check::regional_card`'s; here, the colour
//! it is drawn in.

use bounty_board_check::regional_card::{RegionalBadge, Soon};
use bounty_board_ui_shared::theme::Role;

/// The colour of `badge`; `None` for a neutral one.
pub(crate) fn role_of(badge: &RegionalBadge) -> Option<Role> {
    match badge {
        RegionalBadge::Type(_) => None,
        RegionalBadge::Removed(_) => Some(Role::Removed),
        RegionalBadge::New(_) => Some(Role::New),
        RegionalBadge::Changed(_) => Some(Role::Changed),
        RegionalBadge::OnNow => Some(Role::Soon),
        RegionalBadge::Countdown { soon, .. } => (*soon == Soon::Yes).then_some(Role::Soon),
        RegionalBadge::Registration(..) => Some(Role::Info),
    }
}
