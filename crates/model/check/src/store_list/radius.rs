/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:34.914598
+ Revised: 	2026/12/21 02:15:34.914598
*/

//! The Stores tab's radius slider (the Python app's `ui/views/radius_filter.py`, without the drawing): its stops, the
//! one it is on, and what letting go of it saves.

use bounty_board_settings::{MAX_STORE_RADIUS_KM, Settings};

/// The slider's stops, besides the radii typed in Settings.
pub const RADIUS_STEPS_KM: [i64; 13] = [
    5,
    10,
    15,
    25,
    35,
    50,
    75,
    100,
    150,
    200,
    300,
    400,
    MAX_STORE_RADIUS_KM,
];

/// The slider's stops: [`RADIUS_STEPS_KM`] and `also` (radii typed in Settings), smallest first.
pub fn radius_steps(also: &[i64]) -> Vec<i64> {
    let mut steps: Vec<i64> = RADIUS_STEPS_KM.iter().chain(also).copied().collect();
    steps.sort_unstable();
    steps.dedup();
    steps
}

/// The slider: its stops and the one it is on, while it is dragged too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadiusSlider {
    steps: Vec<i64>,
    at: usize,
}

impl RadiusSlider {
    /// On the radius the tab lists, as `settings` say.
    pub fn new(settings: &Settings) -> Self {
        let listed = settings.store_radius_km();
        let steps = radius_steps(&[settings.stores.radius_km, listed]);
        let at = steps.iter().position(|km| *km == listed).unwrap_or(0);
        Self { steps, at }
    }

    pub fn steps(&self) -> &[i64] {
        &self.steps
    }

    /// The stop it is on.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The radius it is on.
    pub fn km(&self) -> i64 {
        self.steps[self.at]
    }

    /// Onto the stop `at`, or the last one past them.
    pub fn move_to(&mut self, at: usize) {
        self.at = at.min(self.steps.len() - 1);
    }

    /// What letting go of it here saves: `None` on the radius in Settings, which the tab then follows.
    pub fn pick(&self, settings: &Settings) -> Option<i64> {
        (self.km() != settings.stores.radius_km).then_some(self.km())
    }

    /// Whether it is on the radius in Settings already, where its reset button has nothing to do.
    pub fn is_on_settings(&self, settings: &Settings) -> bool {
        self.km() == settings.stores.radius_km
    }
}

/// Whether TCG+ is to be searched again now that the tab lists its radius: when store events are on, home is set
/// and the last search (`covers` says) didn't reach that far.
pub fn searches_again(settings: &Settings, covers: impl FnOnce(i64) -> bool) -> bool {
    let wanted = settings.store_search_radius_km();
    settings.stores.enabled && settings.home.is_set() && !covers(wanted)
}
