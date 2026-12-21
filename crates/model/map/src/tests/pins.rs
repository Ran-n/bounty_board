/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:02:58.094133
+ Revised: 	2026/12/21 02:02:58.094133
*/

//! The pins of a zoom: shared spots, labels, their order, tooltips and what a click on a shared pin does.

use super::{
    assert_approx_pair,
    made_up::{BORDEAUX, PORTO, SYDNEY, english, seeded, today},
};
use crate::{
    Camera, ClusterTap, DotsMismatch, Entry, Fill, GUESS_VIEW, Glyph, Ident, MAX_ZOOM, Marks, Pin,
    PinLayout, PinRole, Side, Tap, cluster_tap, entries, lay_out,
    pins::{TOOLTIP_LINES, group_label, ordinal, soonest_first, unlabelled},
    view_box,
};
use bounty_board_core::{geo::Coordinates, log_capture::logs_at};
use jiff::civil::{Date, date};

fn entry(ident: Ident, at: Coordinates, day: Option<Date>) -> Entry {
    Entry {
        ident,
        coordinates: at,
        label: format!("{ident:?}"),
        day,
        events: 1,
        selected: false,
        role: PinRole::Accent,
        summary: format!("{ident:?} line"),
    }
}

fn venues() -> Vec<Entry> {
    let views = seeded();
    let places: Vec<_> = views.iter().map(|view| vec![view.clone()]).collect();
    let marks = Marks {
        today: today(),
        remind_days: 14,
        selected: None,
        selected_store: None,
    };
    entries(&places, &[], &marks).expect("located")
}

fn labels(pins: &[Pin]) -> Vec<Option<&str>> {
    pins.iter().map(|pin| pin.label.as_deref()).collect()
}

#[test]
fn unit_zoomed_out_every_city_has_its_pin_the_soonest_on_top() {
    english();
    let pins = lay_out(
        &venues(),
        &PinLayout {
            zoom: 2.0,
            ..PinLayout::default()
        },
    );
    let ats: Vec<(f64, f64)> = pins
        .iter()
        .map(|pin| (pin.at.latitude, pin.at.longitude))
        .collect();
    let expected = [BORDEAUX, SYDNEY, PORTO].map(|at| (at.latitude, at.longitude));
    for (at, expected) in ats.into_iter().zip(expected) {
        assert_approx_pair(at, expected); // later events first: the soonest is drawn last, on top
    }
    assert_eq!(
        labels(&pins),
        [
            Some("Bordeaux · 07 NOV"),
            Some("Sydney · 20 OCT"),
            Some("Porto · 10 OCT")
        ]
    );
    assert!(pins.iter().all(|pin| pin.glyph() == Glyph::Cup));
    assert_eq!(pins[2].fill(), Fill::Role(PinRole::Soon));
    assert_eq!(pins[2].tap(), Tap::Open(Ident::Event(1)));
    assert_eq!(pins[2].tooltip(), ["Porto · Regional · 10 OCT"]);
}

#[test]
fn unit_the_selected_pin_is_drawn_last_in_the_text_colour() {
    let mut venues = venues();
    venues[2].selected = true;
    let pins = lay_out(
        &venues,
        &PinLayout {
            zoom: 2.0,
            ..PinLayout::default()
        },
    );
    let last = pins.last().expect("pins");
    assert_eq!(
        (last.lead().ident, last.fill()),
        (Ident::Event(3), Fill::Selected)
    );
    assert!(last.is_selected());
}

#[test]
fn unit_venues_on_one_spot_share_a_pin_labelled_by_the_soonest() {
    let here = Coordinates::new(41.15, -8.61);
    let shared = [
        entry(Ident::Event(1), here, Some(date(2026, 11, 7))),
        entry(
            Ident::Store(7),
            Coordinates::new(41.1501, -8.61),
            Some(date(2026, 10, 10)),
        ),
    ];
    let [pin] = <[Pin; 1]>::try_from(lay_out(
        &shared,
        &PinLayout {
            zoom: 6.0,
            ..PinLayout::default()
        },
    ))
    .expect("one pin");
    assert_eq!(pin.lead().ident, Ident::Store(7), "the soonest first");
    assert_eq!(pin.label.as_deref(), Some("Store(7) +1"));
    assert_eq!(
        (pin.glyph(), pin.tap()),
        (Glyph::Cup, Tap::Cluster),
        "a cup when a tournament is there"
    );
    let stores = [
        entry(Ident::Store(7), here, None),
        entry(Ident::Store(8), here, None),
    ];
    let [pin] = <[Pin; 1]>::try_from(lay_out(
        &stores,
        &PinLayout {
            zoom: 6.0,
            ..PinLayout::default()
        },
    ))
    .expect("one pin");
    assert_eq!(pin.glyph(), Glyph::Shop);
}

#[test]
fn unit_a_shared_pin_lists_eight_venues_and_counts_the_rest() {
    english();
    let crowd: Vec<Entry> = (0..9)
        .map(|at| entry(Ident::Event(at), PORTO, None))
        .collect();
    let [pin] = <[Pin; 1]>::try_from(lay_out(
        &crowd,
        &PinLayout {
            zoom: 2.0,
            ..PinLayout::default()
        },
    ))
    .expect("one pin");
    let lines = pin.tooltip();
    assert_eq!(lines.len(), TOOLTIP_LINES + 1);
    assert_eq!(lines.last().map(String::as_str), Some("+1 more"));
}

#[test]
fn unit_a_label_turns_inwards_and_keeps_off_home_and_the_edge() {
    english();
    let porto = &venues()[..1];
    let open = lay_out(
        porto,
        &PinLayout {
            zoom: 6.0,
            ..PinLayout::default()
        },
    );
    assert_eq!(open[0].side, Side::Right);
    let home = PinLayout {
        zoom: 6.0,
        home: Some(Coordinates::new(41.15, -8.4)),
        ..PinLayout::default()
    };
    assert_eq!(
        lay_out(porto, &home)[0].side,
        Side::Left,
        "off home's house"
    );
    let edge = Camera::new(Coordinates::new(41.15, -18.5), 6.0);
    let view = Some(view_box(edge.centre, edge.zoom, GUESS_VIEW));
    let clipped = lay_out(
        porto,
        &PinLayout {
            zoom: 6.0,
            view,
            home: None,
        },
    );
    assert_eq!(
        (clipped[0].side, clipped[0].label.is_some()),
        (Side::Left, true)
    );
}

#[test]
fn unit_a_pin_s_label_counts_every_other_event_and_its_order_is_its_soonest_day() {
    let mut two = entry(Ident::Event(1), PORTO, Some(date(2026, 12, 5)));
    two.events = 2;
    let other = entry(Ident::Event(9), PORTO, None);
    assert_eq!(group_label(&[two.clone(), other.clone()]), "Event(1) +2");
    assert_eq!(group_label(std::slice::from_ref(&other)), "Event(9)");
    assert_eq!(
        ordinal(std::slice::from_ref(&other)),
        Date::MAX,
        "undated: the latest"
    );
    assert_eq!(ordinal(&[other.clone(), two.clone()]), date(2026, 12, 5));
    let sorted = soonest_first(vec![other, two]);
    assert_eq!(sorted[0].ident, Ident::Event(1));
}

#[test]
fn unit_a_shared_pin_zooms_in_where_zooming_splits_it_and_lists_it_where_not() {
    let near = [
        entry(Ident::Event(1), PORTO, None),
        entry(Ident::Event(2), Coordinates::new(41.17, -8.63), None),
    ];
    let ClusterTap::Zoom(camera) = cluster_tap(&near, 2.0, GUESS_VIEW) else {
        panic!("a zoom");
    };
    assert!(camera.zoom >= 3.0 && camera.zoom <= MAX_ZOOM);
    assert!(
        (camera.centre.latitude - 41.16).abs() < 1e-3
            && (camera.centre.longitude + 8.62).abs() < 1e-3
    );
    let one_spot = [
        entry(Ident::Event(1), PORTO, None),
        entry(Ident::Store(7), Coordinates::new(41.15006, -8.61), None),
    ];
    let listed = ClusterTap::Choose(vec![Ident::Event(1), Ident::Store(7)]);
    assert_eq!(cluster_tap(&one_spot, 5.0, GUESS_VIEW), listed);
    assert_eq!(
        cluster_tap(&near, MAX_ZOOM, GUESS_VIEW),
        ClusterTap::Choose(vec![Ident::Event(1), Ident::Event(2)])
    );
}

#[test]
fn unit_labels_that_can_t_be_placed_are_left_off_and_logged() {
    let (sides, log) = logs_at(tracing::Level::ERROR, || {
        unlabelled(&DotsMismatch { spots: 3, dots: 2 })
    });
    assert_eq!(sides, [None, None, None]);
    assert!(log.contains("can't be placed"), "{log}");
}
