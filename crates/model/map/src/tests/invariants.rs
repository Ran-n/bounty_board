/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:39:42.809619
+ Revised: 	2026/12/16 00:57:02.008973
*/

//! Property tests of the layout's own invariants (beyond the Python ones in `crowds`): the projection undoes
//! itself, stacks share the spots out, a fitted zoom fits, a pin's dot stays centred and a tile exists only
//! inside its grid.

use super::approx_pair;
use crate::{
    Fit, Selection, Shade, Side, Size, Spot, TILE_MAX_ZOOM, TileKey, TileLayer, fit_zoom, pin_box,
    project, stack, unproject,
};
use bounty_board_core::geo::Coordinates;
use proptest::prelude::*;

fn place() -> impl Strategy<Value = (f64, f64)> {
    (-85.0..=85.0f64, -180.0..=180.0f64)
}

proptest! {
    #[test]
    fn property_unproject_undoes_project_anywhere((lat, lon) in place(), zoom in 0.0..=18.0f64) {
        let (x, y) = project(lat, lon, zoom);
        let back = unproject(x, y, zoom);
        prop_assert!(
            (back.0 - lat).abs() < 1e-9 && (back.1 - lon).abs() < 1e-9,
            "{back:?} vs {:?}", (lat, lon)
        );
    }

    #[test]
    fn property_stack_puts_every_spot_in_one_group_in_order(
        places in proptest::collection::vec(place(), 0..=40),
        zoom in 0.0..=18.0f64,
        radius in -5.0..=80.0f64,
    ) {
        let spots: Vec<Spot> = places.iter().map(|&(lat, lon)| Spot::new(lat, lon, 0.0, 0.0)).collect();
        let groups = stack(&spots, zoom, radius);
        let mut seen: Vec<usize> = groups.iter().flatten().copied().collect();
        prop_assert!(groups.iter().all(|g| !g.is_empty() && g.windows(2).all(|w| w[0] < w[1])));
        prop_assert!(groups.windows(2).all(|w| w[0][0] < w[1][0]), "groups in the order they were made");
        seen.sort_unstable();
        prop_assert_eq!(seen, (0..spots.len()).collect::<Vec<_>>());
    }

    #[test]
    fn property_a_fitted_zoom_fits_every_point_and_never_passes_the_cap(
        places in proptest::collection::vec(place(), 2..=8),
        (width, height) in (50.0..=2000.0f64, 50.0..=1200.0f64),
        padding in 0.0..=20.0f64,
        max_zoom in 0.0..=18.0f64,
    ) {
        let points: Vec<Coordinates> = places.iter().map(|&(lat, lon)| Coordinates::new(lat, lon)).collect();
        let fit = Fit { size: Size::new(width, height), padding, max_zoom };
        let zoom = fit_zoom(&points, &fit);
        prop_assert!(zoom <= max_zoom);
        let pixels: Vec<(f64, f64)> = places.iter().map(|&(lat, lon)| project(lat, lon, zoom)).collect();
        let span = |axis: fn(&(f64, f64)) -> f64| {
            let values = pixels.iter().map(axis);
            values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
        };
        prop_assert!(span(|p| p.0) <= (width - 2.0 * padding) * (1.0 + 1e-9));
        prop_assert!(span(|p| p.1) <= (height - 2.0 * padding) * (1.0 + 1e-9));
    }

    #[test]
    fn property_a_pin_keeps_its_dot_centred_and_its_label_inside(
        label in proptest::option::of(proptest::collection::vec(any::<char>(), 0..=20).prop_map(String::from_iter)),
        selected in any::<bool>(),
        right in any::<bool>(),
    ) {
        let selection = if selected { Selection::Selected } else { Selection::Plain };
        let side = if right { Side::Right } else { Side::Left };
        let pin = pin_box(Coordinates::new(41.15, -8.61), selection, label.as_deref(), side);
        prop_assert!(approx_pair(
            (pin.dot_left + pin.dot / 2.0, pin.dot_top + pin.dot / 2.0),
            (pin.width / 2.0, pin.height / 2.0),
        ));
        if let Some(text) = &pin.label {
            prop_assert!(text.left >= 0.0 && text.left + text.width <= pin.width * (1.0 + 1e-12));
            prop_assert!(text.top >= 0.0 && text.top + text.height <= pin.height);
        }
        prop_assert_eq!(
            pin.label.map(|text| text.text),
            label.filter(|text| !text.is_empty())
        );
    }

    #[test]
    fn property_a_tile_exists_only_inside_its_grid(zoom in 0u8..=40, x in any::<u32>(), y in any::<u32>()) {
        let key = TileKey::new(TileLayer::Base(Shade::Light), zoom, x, y);
        let side = 1u64 << zoom.min(32);
        prop_assert_eq!(
            key.in_range(),
            zoom <= TILE_MAX_ZOOM && u64::from(x) < side && u64::from(y) < side
        );
    }
}
