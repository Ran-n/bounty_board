/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:31.045683
+ Revised: 	2026/12/15 19:39:42.843714
*/

//! `tests/ui/test_map_clusters.py`'s property tests and the crowd: the fast layout gives the same answers as the
//! greedy scans first written, text widths add up, and hundreds of venues lay out at once.

use crate::stacks::distance;
use crate::{
    Block, LabelLayout, PixelBox, Side, Size, Spot, Weight, place_labels, project, stack,
    text_width, view_box,
};
use bounty_board_core::geo::Coordinates;
use proptest::prelude::*;

use super::approx;

fn square(x: f64, y: f64, size: f64) -> PixelBox {
    PixelBox {
        left: x - size / 2.0,
        top: y - size / 2.0,
        right: x + size / 2.0,
        bottom: y + size / 2.0,
    }
}

fn overlap(a: &PixelBox, b: &PixelBox) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

fn inside(a: &PixelBox, view: Option<PixelBox>) -> bool {
    view.is_none_or(|v| {
        v.left <= a.left && a.right <= v.right && v.top <= a.top && a.bottom <= v.bottom
    })
}

/// The greedy layout as first written: every candidate box tested against every box taken.
fn naive_place_labels(spots: &[Spot], layout: &LabelLayout<'_>) -> Vec<Option<Side>> {
    let points: Vec<_> = spots
        .iter()
        .map(|s| project(s.latitude, s.longitude, layout.zoom))
        .collect();
    let sizes = layout
        .dots
        .map_or_else(|| vec![layout.dot; spots.len()], <[f64]>::to_vec);
    let mut taken: Vec<PixelBox> = points
        .iter()
        .zip(&sizes)
        .map(|(&(x, y), &size)| square(x, y, size))
        .collect();
    taken.extend(layout.blocks.iter().map(|b| {
        let (x, y) = project(b.latitude, b.longitude, layout.zoom);
        square(x, y, b.diameter)
    }));
    let mut placed = Vec::new();
    for ((spot, &point), &size) in spots.iter().zip(&points).zip(&sizes) {
        let side = candidates(spot, point, size, layout.gap)
            .into_iter()
            .find(|(_, b)| {
                spot.width > 0.0 && inside(b, layout.view) && !taken.iter().any(|t| overlap(b, t))
            });
        if let Some((_, b)) = side {
            taken.push(b);
        }
        placed.push(side.map(|(name, _)| name));
    }
    placed
}

/// The label's box right of its dot, then left.
fn candidates(spot: &Spot, (x, y): (f64, f64), size: f64, gap: f64) -> [(Side, PixelBox); 2] {
    let (near, far) = (size / 2.0 + gap, size / 2.0 + gap + spot.width);
    let (top, bottom) = (y - spot.height / 2.0, y + spot.height / 2.0);
    [
        (
            Side::Right,
            PixelBox {
                left: x + near,
                top,
                right: x + far,
                bottom,
            },
        ),
        (
            Side::Left,
            PixelBox {
                left: x - far,
                top,
                right: x - near,
                bottom,
            },
        ),
    ]
}

fn naive_stack(spots: &[Spot], zoom: f64, radius: f64) -> Vec<Vec<usize>> {
    let points: Vec<_> = spots
        .iter()
        .map(|s| project(s.latitude, s.longitude, zoom))
        .collect();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, &point) in points.iter().enumerate() {
        match groups
            .iter_mut()
            .find(|g| distance(points[g[0]], point) < radius)
        {
            Some(home) => home.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups
}

fn crowd() -> impl Strategy<Value = Vec<Spot>> {
    proptest::collection::vec(
        (
            40.0..=40.4f64,
            -4.0..=-3.5f64,
            prop::sample::select(vec![0.0, 30.0, 90.0, 160.0, 250.0]),
            prop::sample::select(vec![0.0, 18.0]),
        )
            .prop_map(|(lat, lon, width, height)| Spot::new(lat, lon, width, height)),
        0..=60,
    )
}

fn weight() -> impl Strategy<Value = Weight> {
    prop_oneof![Just(Weight::Regular), Just(Weight::Bold)]
}

fn blocks() -> impl Strategy<Value = Vec<Block>> {
    proptest::collection::vec(
        (40.0..=40.4f64, -4.0..=-3.5f64, 5.0..=40.0f64)
            .prop_map(|(lat, lon, diameter)| Block::new(lat, lon, diameter)),
        0..=4,
    )
}

proptest! {
    #[test]
    fn property_text_width_adds_up_and_never_shrinks_as_text_grows(
        head in proptest::collection::vec(any::<char>(), 0..=30).prop_map(String::from_iter),
        tail in proptest::collection::vec(any::<char>(), 1..=5).prop_map(String::from_iter),
        size in 1.0..=40.0f64,
        weight in weight(),
    ) {
        let whole = text_width(&format!("{head}{tail}"), size, weight);
        let parts = text_width(&head, size, weight) + text_width(&tail, size, weight);
        prop_assert!(approx(whole, parts), "{whole} vs {parts}");
        prop_assert!(whole > text_width(&head, size, weight));
    }

    #[test]
    fn property_stack_matches_the_scan_of_every_group(
        spots in crowd(),
        zoom in 7.0..=15.0f64,
        radius in 1.0..=40.0f64,
    ) {
        prop_assert_eq!(stack(&spots, zoom, radius), naive_stack(&spots, zoom, radius));
    }

    #[test]
    fn property_place_labels_matches_testing_every_box_taken(
        spots in crowd(),
        (zoom, dot, gap) in (7.0..=15.0f64, 2.0..=30.0f64, 0.0..=8.0f64),
        blocks in blocks(),
        view in proptest::option::of((100.0..=1500.0f64, 100.0..=900.0f64)),
        bigger in proptest::option::of(proptest::collection::vec(any::<bool>(), 60)),
    ) {
        let view = view.map(|(width, height)| {
            view_box(Coordinates::new(40.2, -3.75), zoom, Size::new(width, height))
        });
        let dots: Option<Vec<f64>> = bigger.map(|picks| {
            picks[..spots.len()].iter().map(|&big| if big { dot * 1.3 } else { dot }).collect()
        });
        let layout = LabelLayout { zoom, dot, gap, blocks: &blocks, view, dots: dots.as_deref() };
        prop_assert_eq!(place_labels(&spots, &layout).expect("a dot per spot"), naive_place_labels(&spots, &layout));
    }
}

#[test]
fn test_a_crowd_of_hundreds_is_laid_out_quickly() {
    let spots: Vec<Spot> = (0..600u32)
        .map(|i| {
            let (row, column) = (f64::from(i % 30), f64::from(i / 30));
            Spot::new(40.0 + row * 0.01, -4.0 + column * 0.01, 120.0, 18.0)
        })
        .collect();
    let placed = place_labels(&spots, &LabelLayout::new(9.0, 16.0, 4.0)).expect("no dots");
    assert_eq!(placed.len(), 600);
    assert_eq!(
        stack(&spots, 9.0, 16.0).iter().map(Vec::len).sum::<usize>(),
        600
    );
}
