/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:58:16.928008
+ Revised: 	2026/12/21 02:58:16.928008
*/

//! Where the list is scrolled to once it holds other cards; its lines are `bounty_board_check::month_rows`'.

/// Where the list is scrolled to once it holds other cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scroll {
    /// The user asked for another list: from its top.
    Top,
    /// The same list, read again.
    Stay,
}
