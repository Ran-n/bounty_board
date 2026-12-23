/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:39:45.942941
+ Revised: 	2026/12/23 17:52:38.823953
*/

//! Going from pin to pin with the arrow keys: the nearest one the way the key points.

/// Which way an arrow key points on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

impl Way {
    /// How far `by` (right, down) goes this way, and how far aside of it.
    fn split(self, (right, down): (f64, f64)) -> (f64, f64) {
        match self {
            Self::Left => (-right, down.abs()),
            Self::Right => (right, down.abs()),
            Self::Up => (-down, right.abs()),
            Self::Down => (down, right.abs()),
        }
    }

    /// How far a map of `size` (width, height) is dragged to show what lies this way: a quarter of it.
    pub fn pan(self, (width, height): (f64, f64)) -> (f64, f64) {
        match self {
            Self::Left => (width / 4.0, 0.0),
            Self::Right => (-width / 4.0, 0.0),
            Self::Up => (0.0, height / 4.0),
            Self::Down => (0.0, -height / 4.0),
        }
    }
}

/// Which of `places` (pixels right and down) is nearest to `from` within 45 degrees either side of `way`; of two as
/// near, the straighter one, then the first. `None` when none lies that way; a place at `from` itself never does.
pub fn next_place(places: &[(f64, f64)], from: (f64, f64), way: Way) -> Option<usize> {
    let ahead = places.iter().enumerate().filter_map(|(at, place)| {
        let (along, aside) = way.split((place.0 - from.0, place.1 - from.1));
        (along > 0.0 && aside <= along).then(|| (along.hypot(aside), aside, at))
    });
    ahead
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, at)| at)
}
