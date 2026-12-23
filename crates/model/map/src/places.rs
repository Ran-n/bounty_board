/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.393468
+ Revised: 	2026/12/15 19:35:30.393468
*/

//! A venue's place on the map.

use bounty_board_core::geo::Coordinates;

/// A venue with no coordinates reached the map: a bug in the filtering before it (the board leaves unplaced
/// venues out), not something the map can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a venue without coordinates reached the map")]
pub struct VenueWithoutCoordinates;

/// A venue's position on the map. Only located venues get here: the board's grouping by place and the store
/// places leave the others out, so a missing position is refused as a bug.
pub fn located(coordinates: Option<Coordinates>) -> Result<Coordinates, VenueWithoutCoordinates> {
    coordinates.ok_or(VenueWithoutCoordinates)
}
