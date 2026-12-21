/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:44:01.624123
+ Revised: 	2026/12/21 01:44:01.624123
*/

//! The pins of a camera's zoom (the Python app's `MapView._layers` and `_pin`): venues whose dots would sit on one
//! another share a pin at the middle of their real points, each pin's label goes where it covers nothing (or is
//! left off), and the pins come least important first, so the selected one and then the soonest are drawn on top.

use crate::camera::{Camera, FIT_PADDING, MAX_ZOOM};
use crate::dots::{DOT, LABEL_GAP, LABEL_HEIGHT, Selection, dot_size, label_width};
use crate::labels::{Block, DotsMismatch, LabelLayout, Side, Spot, place_labels};
use crate::projection::{PixelBox, Size};
use crate::stacks::{Fit, centre, centroid, fit_zoom, stack};
use crate::venues::{Entry, Ident, PinRole, count};
use bounty_board_core::geo::Coordinates;
use bounty_board_i18n::tn;
use jiff::civil::Date;

/// The home pin's diameter.
pub const HOME_SIZE: f64 = 30.0;
/// The middle of the home pin, its house: labels may cross the ring around it but keep clear of this.
pub const HOME_ICON: f64 = 18.0;
/// The most venues a shared pin's tooltip lists; the rest are counted.
pub const TOOLTIP_LINES: usize = 8;

/// What a pin is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// The text colour: the pin whose panel is open.
    Selected,
    Role(PinRole),
}

/// The small picture on a pin's dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    /// A cup: a tournament, or tournaments and stores together.
    Cup,
    /// A shop: stores alone.
    Shop,
}

/// What a click on a pin does.
#[derive(Clone, Debug, PartialEq)]
pub enum Tap {
    /// Opens the venue's panel.
    Open(Ident),
    /// Zooms in on the venues sharing the pin, or lists them ([`cluster_tap`]).
    Cluster,
}

/// One pin: the venues it stands for (the soonest first), where it stands and its label, if it has room.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub members: Vec<Entry>,
    pub at: Coordinates,
    pub label: Option<String>,
    pub side: Side,
}

impl Pin {
    pub fn lead(&self) -> &Entry {
        &self.members[0]
    }

    pub fn is_selected(&self) -> bool {
        self.members.iter().any(|entry| entry.selected)
    }

    pub fn fill(&self) -> Fill {
        if self.is_selected() {
            Fill::Selected
        } else {
            Fill::Role(self.lead().role)
        }
    }

    pub fn glyph(&self) -> Glyph {
        if self.members.iter().all(Entry::is_store) {
            Glyph::Shop
        } else {
            Glyph::Cup
        }
    }

    /// One line per venue, the first [`TOOLTIP_LINES`] of them, then how many more there are.
    pub fn tooltip(&self) -> Vec<String> {
        let shown = self.members.iter().take(TOOLTIP_LINES);
        let mut lines: Vec<String> = shown.map(|entry| entry.summary.clone()).collect();
        if self.members.len() > TOOLTIP_LINES {
            lines.push(tn(
                "map.more",
                count(self.members.len() - TOOLTIP_LINES),
                &[],
            ));
        }
        lines
    }

    pub fn tap(&self) -> Tap {
        match self.members.as_slice() {
            [only] => Tap::Open(only.ident),
            _ => Tap::Cluster,
        }
    }
}

/// What the pins are laid out for: the zoom, what the camera shows (labels stay inside it) and home (labels keep
/// clear of its house).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PinLayout {
    pub zoom: f64,
    pub view: Option<PixelBox>,
    pub home: Option<Coordinates>,
}

/// The pins of `entries`, in drawing order: least important first.
pub fn lay_out(entries: &[Entry], layout: &PinLayout) -> Vec<Pin> {
    let spots: Vec<Spot> = entries
        .iter()
        .map(|entry| spot_of(entry.coordinates))
        .collect();
    let mut groups: Vec<Vec<Entry>> = stack(&spots, layout.zoom, DOT)
        .into_iter()
        .map(|group| soonest_first(group.iter().map(|&at| entries[at].clone()).collect()))
        .collect();
    groups.sort_by_key(|group| (!group.iter().any(|entry| entry.selected), ordinal(group)));
    let labels: Vec<String> = groups.iter().map(|group| group_label(group)).collect();
    let centres: Vec<Coordinates> = groups.iter().map(|group| middle(group)).collect();
    let sides = sides(&groups, (&centres, &labels), layout);
    let pins = groups.into_iter().zip(centres).zip(labels).zip(sides);
    let mut pins: Vec<Pin> = pins
        .map(|(((members, at), text), side)| Pin {
            members,
            at,
            label: side.map(|_| text),
            side: side.unwrap_or(Side::Right),
        })
        .collect();
    pins.reverse();
    pins
}

fn sides(
    groups: &[Vec<Entry>],
    (centres, labels): (&[Coordinates], &[String]),
    layout: &PinLayout,
) -> Vec<Option<Side>> {
    let spots: Vec<Spot> = centres
        .iter()
        .zip(labels)
        .map(|(at, text)| Spot::new(at.latitude, at.longitude, label_width(text), LABEL_HEIGHT))
        .collect();
    let dots: Vec<f64> = groups
        .iter()
        .map(|group| dot_size(selection_of(group)))
        .collect();
    let blocks: Vec<Block> = layout
        .home
        .iter()
        .map(|home| Block::new(home.latitude, home.longitude, HOME_ICON))
        .collect();
    let label_layout = LabelLayout {
        blocks: &blocks,
        view: layout.view,
        dots: Some(&dots),
        ..LabelLayout::new(layout.zoom, DOT, LABEL_GAP)
    };
    place_labels(&spots, &label_layout).unwrap_or_else(|mismatch| unlabelled(&mismatch))
}

/// No label at all, when they can't be placed (a bug: every pin has its dot's size); logged.
pub(crate) fn unlabelled(mismatch: &DotsMismatch) -> Vec<Option<Side>> {
    tracing::error!(target: crate::TARGET, "the pins' labels can't be placed: {mismatch}");
    vec![None; mismatch.spots]
}

fn selection_of(group: &[Entry]) -> Selection {
    if group.iter().any(|entry| entry.selected) {
        Selection::Selected
    } else {
        Selection::Plain
    }
}

fn spot_of(at: Coordinates) -> Spot {
    Spot::new(at.latitude, at.longitude, 0.0, 0.0)
}

/// The middle of a group's real points.
fn middle(group: &[Entry]) -> Coordinates {
    let spots: Vec<Spot> = group
        .iter()
        .map(|entry| spot_of(entry.coordinates))
        .collect();
    let (latitude, longitude) = centroid(&spots).unwrap_or((0.0, 0.0));
    Coordinates::new(latitude, longitude)
}

/// A pin's label: the soonest venue's, then "+N" for every other event the pin stands for.
pub fn group_label(members: &[Entry]) -> String {
    let others = members.iter().map(|entry| entry.events).sum::<usize>() - 1;
    if others == 0 {
        members[0].label.clone()
    } else {
        format!("{} +{others}", members[0].label)
    }
}

/// The soonest day among a group's venues; undated venues count as the latest.
pub fn ordinal(members: &[Entry]) -> Date {
    let days = members.iter().filter_map(|entry| entry.day);
    days.min().unwrap_or(Date::MAX)
}

/// The venues, the soonest first (the order is kept between those of one day).
pub fn soonest_first(mut members: Vec<Entry>) -> Vec<Entry> {
    members.sort_by_key(|entry| entry.day.unwrap_or(Date::MAX));
    members
}

/// What a click on a shared pin does.
#[derive(Clone, Debug, PartialEq)]
pub enum ClusterTap {
    /// Zoom in until the venues fill the map, by a level at least, as map apps do.
    Zoom(Camera),
    /// Zooming can't pull them apart (one spot, or the closest zoom already): list them in the panel.
    Choose(Vec<Ident>),
}

/// What a click on the pin `members` share does, the camera being at `zoom` on a map of `size`.
pub fn cluster_tap(members: &[Entry], zoom: f64, size: Size) -> ClusterTap {
    let spots: Vec<Spot> = members
        .iter()
        .map(|entry| spot_of(entry.coordinates))
        .collect();
    if zoom >= MAX_ZOOM || stack(&spots, MAX_ZOOM, DOT).len() < 2 {
        return ClusterTap::Choose(members.iter().map(|entry| entry.ident).collect());
    }
    let points: Vec<Coordinates> = members.iter().map(|entry| entry.coordinates).collect();
    let fit = Fit {
        size,
        padding: FIT_PADDING,
        max_zoom: MAX_ZOOM,
    };
    let zoom = MAX_ZOOM.min((zoom + 1.0).max(fit_zoom(&points, &fit)));
    let (latitude, longitude) = centre(&spots).unwrap_or((0.0, 0.0));
    ClusterTap::Zoom(Camera {
        centre: Coordinates::new(latitude, longitude),
        zoom,
    })
}
