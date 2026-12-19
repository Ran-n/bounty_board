/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.608136
+ Revised: 	2026/12/15 19:35:40.771198
*/

//! Venues that share a dot, where that dot stands, and the zoom that fits a set of points.

use std::collections::HashMap;

use bounty_board_core::geo::Coordinates;

use crate::labels::Spot;
use crate::projection::{Size, project, unproject};

/// Indices of `spots` grouped by distance at `zoom`: a spot joins the first group whose first spot is within
/// `radius` pixels, otherwise it starts a new one. No radius (zero or less) keeps every spot alone.
pub fn stack(spots: &[Spot], zoom: f64, radius: f64) -> Vec<Vec<usize>> {
    let points: Vec<(f64, f64)> = spots
        .iter()
        .map(|s| project(s.latitude, s.longitude, zoom))
        .collect();
    if radius.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return (0..points.len()).map(|i| vec![i]).collect();
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    // Group numbers by the radius-wide cell their first spot lies in: a spot within the radius is in a
    // neighbour cell.
    let mut leaders: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        let cell = ((x / radius).floor() as i64, (y / radius).floor() as i64);
        let near = |n: &usize| distance(points[groups[*n][0]], (x, y)) < radius;
        // The first group made, as a plain scan would find.
        let home = neighbours(cell)
            .filter_map(|key| leaders.get(&key))
            .flatten()
            .copied()
            .filter(near)
            .min();
        match home {
            Some(n) => groups[n].push(i),
            None => {
                leaders.entry(cell).or_default().push(groups.len());
                groups.push(vec![i]);
            }
        }
    }
    groups
}

/// The straight distance between two pixels (Python's `math.dist`).
pub(crate) fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The cell and its eight neighbours.
fn neighbours((cx, cy): (i64, i64)) -> impl Iterator<Item = (i64, i64)> {
    [-1, 0, 1]
        .into_iter()
        .flat_map(move |dx| [-1, 0, 1].into_iter().map(move |dy| (cx + dx, cy + dy)))
}

/// The sum of `values` as Python 3.12's `sum()` adds floats: compensated (Neumaier), so the last bits match.
pub(crate) fn python_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut total, mut compensation) = (0.0f64, 0.0f64);
    for x in values {
        let t = total + x;
        compensation += if total.abs() >= x.abs() {
            (total - t) + x
        } else {
            (x - t) + total
        };
        total = t;
    }
    if compensation != 0.0 && compensation.is_finite() {
        total += compensation;
    }
    total
}

fn points_at_zero(spots: &[Spot]) -> Vec<(f64, f64)> {
    spots
        .iter()
        .map(|s| project(s.latitude, s.longitude, 0.0))
        .collect()
}

/// (latitude, longitude) of the mean of the spots' points in Web Mercator, where the map draws them; `None` for
/// no spots.
pub fn centroid(spots: &[Spot]) -> Option<(f64, f64)> {
    let points = points_at_zero(spots);
    if points.is_empty() {
        return None;
    }
    let count = points.len() as f64;
    let x = python_sum(points.iter().map(|p| p.0)) / count;
    let y = python_sum(points.iter().map(|p| p.1)) / count;
    Some(unproject(x, y, 0.0))
}

/// (latitude, longitude) at the middle of the box around the spots' points, in Web Mercator; `None` for no
/// spots.
pub fn centre(spots: &[Spot]) -> Option<(f64, f64)> {
    let points = points_at_zero(spots);
    let (first, rest) = points.split_first()?;
    let (mut low, mut high) = (*first, *first);
    for &(x, y) in rest {
        (low.0, high.0) = (low.0.min(x), high.0.max(x));
        (low.1, high.1) = (low.1.min(y), high.1.max(y));
    }
    Some(unproject(
        (low.0 + high.0) / 2.0,
        (low.1 + high.1) / 2.0,
        0.0,
    ))
}

/// The view [`fit_zoom`] fits points into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// The map's size on screen.
    pub size: Size,
    /// Room kept free on every side.
    pub padding: f64,
    /// The highest zoom the answer may be.
    pub max_zoom: f64,
}

/// Highest zoom (at most the fit's `max_zoom`) where every point fits the view; `max_zoom` for fewer than two.
pub fn fit_zoom(points: &[Coordinates], fit: &Fit) -> f64 {
    if points.len() < 2 {
        return fit.max_zoom;
    }
    let projected: Vec<(f64, f64)> = points
        .iter()
        .map(|p| project(p.latitude, p.longitude, 0.0))
        .collect();
    let span = |axis: fn(&(f64, f64)) -> f64| {
        let values = projected.iter().map(axis);
        values.clone().fold(f64::NEG_INFINITY, f64::max) - values.fold(f64::INFINITY, f64::min)
    };
    let room = |side: f64| (side - 2.0 * fit.padding).max(1.0);
    [
        (room(fit.size.width), span(|p| p.0)),
        (room(fit.size.height), span(|p| p.1)),
    ]
    .into_iter()
    .filter(|&(_, span)| span > 0.0)
    .map(|(room, span)| (room / span).log2())
    .fold(fit.max_zoom, f64::min)
}
