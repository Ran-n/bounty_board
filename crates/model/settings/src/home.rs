/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.629749
+ Revised: 	2026/12/15 14:29:26.734725
*/

//! The user's home location: what distances are measured from and store events are searched around.

use crate::preferences::Settings;
use bounty_board_core::geo::Coordinates;
use serde::{Deserialize, Serialize};

/// Where the user lives, for distances and the store events around it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeLocation {
    pub label: String,
    #[serde(with = "crate::python_floats::optional")]
    pub latitude: Option<f64>,
    #[serde(with = "crate::python_floats::optional")]
    pub longitude: Option<f64>,
}

impl HomeLocation {
    /// (latitude, longitude), or `None` while the home location has none.
    pub fn point(&self) -> Option<(f64, f64)> {
        Some((self.latitude?, self.longitude?))
    }

    pub fn is_set(&self) -> bool {
        self.point().is_some()
    }

    /// The home as coordinates, when it has both.
    pub fn coordinates(&self) -> Option<Coordinates> {
        self.point()
            .map(|(latitude, longitude)| Coordinates::new(latitude, longitude))
    }
}

/// The home location in the settings, used by the board and the auto-entry rules (`home_of` in Python).
pub fn home_of(settings: &Settings) -> Option<Coordinates> {
    settings.home.coordinates()
}
