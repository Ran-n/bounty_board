/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.242712
+ Revised: 	2026/12/15 19:35:40.579031
*/

//! Which side of its dot each label goes, or none: in priority order, right or else left, where it covers no
//! dot, no block and no label placed before it, and stays inside the view when that is known.

use crate::grid::BoxGrid;

use crate::projection::{PixelBox, project};

/// Smallest grid cell, in pixels, for the box index.
const MIN_CELL: f64 = 64.0;

/// Where a pin's dot is and the size of the label beside it, in pixels (a zero-width spot has no label).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub latitude: f64,
    pub longitude: f64,
    pub width: f64,
    pub height: f64,
}

impl Spot {
    pub fn new(latitude: f64, longitude: f64, width: f64, height: f64) -> Self {
        Self {
            latitude,
            longitude,
            width,
            height,
        }
    }
}

/// Which side of its dot a label sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Right,
    Left,
}

impl Side {
    /// The name the Python app gives the side (`"right"`, `"left"`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
        }
    }
}

/// Something round on the map that no label may cover (the home pin's middle): its centre and diameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub latitude: f64,
    pub longitude: f64,
    pub diameter: f64,
}

impl Block {
    pub fn new(latitude: f64, longitude: f64, diameter: f64) -> Self {
        Self {
            latitude,
            longitude,
            diameter,
        }
    }
}

/// How [`place_labels`] lays the labels out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LabelLayout<'a> {
    /// The zoom the map is drawn at.
    pub zoom: f64,
    /// Every dot's diameter, unless `dots` gives each its own.
    pub dot: f64,
    /// Space between a dot and its label.
    pub gap: f64,
    /// Dots of things other than the spots that no label may cover.
    pub blocks: &'a [Block],
    /// The map on screen, in pixels at `zoom`, when it is known: labels stay inside it.
    pub view: Option<PixelBox>,
    /// Each spot's own dot diameter (the selected pin's is bigger), in the spots' order.
    pub dots: Option<&'a [f64]>,
}

impl LabelLayout<'_> {
    /// Labels at `zoom` beside `dot`-wide dots, `gap` pixels away; no blocks, no view, no dots of their own.
    pub fn new(zoom: f64, dot: f64, gap: f64) -> Self {
        Self {
            zoom,
            dot,
            gap,
            ..Self::default()
        }
    }
}

/// `dots` gave another number of diameters than there are spots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{dots} dot diameters for {spots} spots")]
pub struct DotsMismatch {
    pub spots: usize,
    pub dots: usize,
}

/// Where each of `spots` shows its label (`None`: left off), taken in the order given.
///
/// A spot's label is a `width` × `height` box `gap` pixels beside its dot, centred on it vertically; a zero-width
/// spot has none. A label goes right of its dot, or else left, where it covers no dot (every spot's, and each
/// block's), no label placed before it, and stays inside the view when that is known.
pub fn place_labels(
    spots: &[Spot],
    layout: &LabelLayout<'_>,
) -> Result<Vec<Option<Side>>, DotsMismatch> {
    let sizes = match layout.dots {
        Some(dots) if dots.len() != spots.len() => {
            return Err(DotsMismatch {
                spots: spots.len(),
                dots: dots.len(),
            });
        }
        Some(dots) => dots.to_vec(),
        None => vec![layout.dot; spots.len()],
    };
    let dots: Vec<Dot> = spots
        .iter()
        .zip(sizes)
        .map(|(s, size)| {
            let (x, y) = project(s.latitude, s.longitude, layout.zoom);
            Dot { x, y, size }
        })
        .collect();
    let mut taken = taken_dots(spots, &dots, layout);
    Ok(spots
        .iter()
        .zip(&dots)
        .map(|(spot, dot)| place_one(spot, dot, layout, &mut taken))
        .collect())
}

/// A spot's dot: its centre, in pixels at the layout's zoom, and its diameter.
struct Dot {
    x: f64,
    y: f64,
    size: f64,
}

/// The grid with every spot's dot and every block in it.
fn taken_dots(spots: &[Spot], dots: &[Dot], layout: &LabelLayout<'_>) -> BoxGrid {
    let widest = spots
        .iter()
        .zip(dots)
        .map(|(s, dot)| s.width + layout.gap + dot.size)
        .fold(MIN_CELL, f64::max);
    let mut taken = BoxGrid::new(widest);
    for dot in dots {
        taken.add(PixelBox::square(dot.x, dot.y, dot.size));
    }
    for block in layout.blocks {
        let (x, y) = project(block.latitude, block.longitude, layout.zoom);
        taken.add(PixelBox::square(x, y, block.diameter));
    }
    taken
}

/// The side `spot`'s label takes (and marks taken), or `None`.
fn place_one(
    spot: &Spot,
    dot: &Dot,
    layout: &LabelLayout<'_>,
    taken: &mut BoxGrid,
) -> Option<Side> {
    // Not `<= 0.0`: a NaN width has no label either, as in Python.
    (spot.width > 0.0).then_some(())?;
    let (x, y, size) = (dot.x, dot.y, dot.size);
    let (near, far) = (
        size / 2.0 + layout.gap,
        size / 2.0 + layout.gap + spot.width,
    );
    let (top, bottom) = (y - spot.height / 2.0, y + spot.height / 2.0);
    let right = PixelBox {
        left: x + near,
        top,
        right: x + far,
        bottom,
    };
    let left = PixelBox {
        left: x - far,
        top,
        right: x - near,
        bottom,
    };
    let (side, label) = [(Side::Right, right), (Side::Left, left)]
        .into_iter()
        .find(|(_, label)| {
            layout.view.is_none_or(|view| label.inside(&view)) && !taken.overlaps(label)
        })?;
    taken.add(label);
    Some(side)
}
