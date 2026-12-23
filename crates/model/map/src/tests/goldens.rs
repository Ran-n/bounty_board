/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:31.452632
+ Revised: 	2026/12/23 04:18:08.343790
*/

//! The differential goldens of `scripts/goldens/b3.py` at tag `v1.0.0`: Python's full-width characters
//! (`goldens/east_asian_wide.json`) and what its layout rules compute over a generated corpus
//! (`goldens/layout.json`).

use crate::{
    Block, Fit, LabelLayout, PixelBox, Size, Spot, Weight, centre, centroid, fit_zoom, is_wide,
    label_width, place_labels, project, stack, text_width, unproject, view_box,
};
use bounty_board_core::geo::Coordinates;
use serde_json::Value;

/// Floats are compared to a few units in the last place: the math library may round its last bit otherwise.
fn close(actual: f64, expected: f64) -> bool {
    actual == expected || (actual - expected).abs() <= expected.abs().max(1.0) * 1e-12
}

#[track_caller]
fn assert_close(actual: f64, expected: &Value, case: &Value) {
    let expected = number(expected);
    assert!(close(actual, expected), "{actual} vs {expected} in {case}");
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn numbers(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(number)
        .collect()
}

fn layout() -> Value {
    serde_json::from_str(include_str!("../../goldens/layout.json")).expect("the golden is JSON")
}

fn cases<'a>(golden: &'a Value, name: &str) -> &'a Vec<Value> {
    let cases = golden[name].as_array().expect("a list of cases");
    assert!(!cases.is_empty(), "{name} has cases");
    cases
}

fn spots(value: &Value) -> Vec<Spot> {
    value
        .as_array()
        .expect("spots")
        .iter()
        .map(|s| {
            let s = numbers(s);
            Spot::new(s[0], s[1], s[2], s[3])
        })
        .collect()
}

fn coordinates(value: &Value) -> Vec<Coordinates> {
    value
        .as_array()
        .expect("points")
        .iter()
        .map(|p| Coordinates::new(number(&p[0]), number(&p[1])))
        .collect()
}

#[test]
fn golden_east_asian_wide() {
    let golden: Value = serde_json::from_str(include_str!("../../goldens/east_asian_wide.json"))
        .expect("the golden is JSON");
    let ranges: Vec<(u32, u32)> = golden
        .as_array()
        .expect("ranges")
        .iter()
        .map(|r| {
            let r = numbers(r);
            (r[0] as u32, r[1] as u32)
        })
        .collect();
    assert_eq!(ranges.as_slice(), crate::wide::WIDE.as_slice());
    let python_wide = |code: u32| ranges.iter().any(|&(a, b)| (a..=b).contains(&code));
    for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
        assert_eq!(
            is_wide(c),
            python_wide(u32::from(c)),
            "U+{:04X}",
            u32::from(c)
        );
    }
}

#[test]
fn golden_projections() {
    let golden = layout();
    for case in cases(&golden, "projections") {
        let (lat, lon, zoom) = (
            number(&case["latitude"]),
            number(&case["longitude"]),
            number(&case["zoom"]),
        );
        let (x, y) = project(lat, lon, zoom);
        assert_close(x, &case["x"], case);
        assert_close(y, &case["y"], case);
        let (back_lat, back_lon) = unproject(number(&case["x"]), number(&case["y"]), zoom);
        assert_close(back_lat, &case["back"][0], case);
        assert_close(back_lon, &case["back"][1], case);
    }
    for case in cases(&golden, "views") {
        let centre = Coordinates::new(number(&case["centre"][0]), number(&case["centre"][1]));
        let size = Size::new(number(&case["size"][0]), number(&case["size"][1]));
        let b = view_box(centre, number(&case["zoom"]), size);
        for (i, side) in [b.left, b.top, b.right, b.bottom].into_iter().enumerate() {
            assert_close(side, &case["box"][i], case);
        }
    }
}

#[test]
fn golden_widths() {
    let golden = layout();
    for case in cases(&golden, "widths") {
        let (text, size) = (
            case["text"].as_str().expect("a text"),
            number(&case["size"]),
        );
        assert_close(
            text_width(text, size, Weight::Regular),
            &case["regular"],
            case,
        );
        assert_close(text_width(text, size, Weight::Bold), &case["bold"], case);
        assert_close(label_width(text), &case["label"], case);
    }
}

fn label_case(case: &Value) -> Vec<Value> {
    let blocks: Vec<Block> = case["blocks"]
        .as_array()
        .expect("blocks")
        .iter()
        .map(|b| Block::new(number(&b[0]), number(&b[1]), number(&b[2])))
        .collect();
    let view = case["view"].as_array().map(|v| PixelBox {
        left: number(&v[0]),
        top: number(&v[1]),
        right: number(&v[2]),
        bottom: number(&v[3]),
    });
    let dots = (!case["dots"].is_null()).then(|| numbers(&case["dots"]));
    let layout = LabelLayout {
        zoom: number(&case["zoom"]),
        dot: number(&case["dot"]),
        gap: number(&case["gap"]),
        blocks: &blocks,
        view,
        dots: dots.as_deref(),
    };
    place_labels(&spots(&case["spots"]), &layout)
        .expect("a dot per spot")
        .into_iter()
        .map(|side| side.map_or(Value::Null, |side| Value::from(side.name())))
        .collect()
}

#[test]
fn golden_place_labels() {
    let golden = layout();
    for case in cases(&golden, "labels") {
        assert_eq!(&Value::from(label_case(case)), &case["sides"], "{case}");
    }
}

#[test]
fn golden_stacks() {
    let golden = layout();
    for case in cases(&golden, "stacks") {
        let groups = stack(
            &spots(&case["spots"]),
            number(&case["zoom"]),
            number(&case["radius"]),
        );
        assert_eq!(
            serde_json::to_value(groups).expect("groups"),
            case["groups"],
            "{case}"
        );
    }
}

#[test]
fn golden_middles_and_fits() {
    let golden = layout();
    for case in cases(&golden, "middles") {
        let points: Vec<Spot> = coordinates(&case["points"])
            .iter()
            .map(|p| Spot::new(p.latitude, p.longitude, 0.0, 0.0))
            .collect();
        let middle = centroid(&points).expect("points");
        assert_close(middle.0, &case["centroid"][0], case);
        assert_close(middle.1, &case["centroid"][1], case);
        let middle = centre(&points).expect("points");
        assert_close(middle.0, &case["centre"][0], case);
        assert_close(middle.1, &case["centre"][1], case);
    }
    for case in cases(&golden, "fits") {
        let fit = Fit {
            size: Size::new(number(&case["size"][0]), number(&case["size"][1])),
            padding: number(&case["padding"]),
            max_zoom: number(&case["max_zoom"]),
        };
        assert_close(
            fit_zoom(&coordinates(&case["points"]), &fit),
            &case["zoom"],
            case,
        );
    }
}
