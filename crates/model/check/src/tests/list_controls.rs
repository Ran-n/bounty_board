/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:56:40.552230
+ Revised: 	2026/12/20 01:56:40.552230
*/

//! The ported rules of `tests/ui/test_list_controls.py` and `tests/ui/test_player_filter.py`; what the controls
//! draw of them is tested in `ui/shared`.

use crate::list_controls::{ListOrder, Pick, PlayerFilter};
use bounty_board_players::Player;
use bounty_board_settings::view_state::{EVENT_ORDERS, GOING_ANYONE, PRODUCT_ORDERS};
use std::collections::BTreeSet;

fn ran() -> Player {
    Player {
        id: Some(1),
        username: "ran".to_owned(),
        ..Player::default()
    }
}

fn ana() -> Player {
    Player {
        id: Some(2),
        first_name: "Ana".to_owned(),
        ..Player::default()
    }
}

fn keys(filter: &PlayerFilter) -> Vec<String> {
    let options = filter.options("All", "Anyone");
    options.into_iter().map(|(key, _)| key).collect()
}

#[test]
fn test_the_button_shows_the_order_in_force_and_a_click_goes_to_the_other() {
    let mut order = ListOrder::new(EVENT_ORDERS, "published");
    assert_eq!((order.current(), order.other()), ("published", "soon"));
    order.switch();
    assert_eq!((order.current(), order.other()), ("soon", "published"));
}

#[test]
fn test_an_order_not_offered_falls_back_to_the_first() {
    let order = ListOrder::new(PRODUCT_ORDERS, "nonsense");
    assert_eq!(order.current(), PRODUCT_ORDERS[0]);
}

#[test]
fn test_one_option_per_player_after_all_and_anyone() {
    let cases = [
        (vec![], vec!["", GOING_ANYONE]),
        (vec![ran()], vec!["", GOING_ANYONE, "1"]),
        (vec![ran(), ana()], vec!["", GOING_ANYONE, "1", "2"]),
    ];
    for (players, expected) in cases {
        let mut filter = PlayerFilter::default();
        filter.set_players(&players);
        assert_eq!(keys(&filter), expected);
        let named = filter.options("All", "Anyone");
        assert_eq!(
            (named[0].1.as_str(), named[1].1.as_str()),
            ("All", "Anyone")
        );
    }
}

#[test]
fn test_players_are_listed_by_handle() {
    let mut filter = PlayerFilter::default();
    filter.set_players(&[ran(), ana(), Player::default()]);
    let named = filter.options("", "");
    let names: Vec<_> = named[2..].iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["ran", "Ana"], "and nobody who isn't saved");
}

#[test]
fn test_greyed_out_and_says_why_without_players() {
    let mut filter = PlayerFilter::default();
    filter.set_players(&[]);
    assert!(!filter.has_players());
    filter.set_players(&[ran()]);
    assert!(filter.has_players());
}

#[test]
fn test_picked() {
    let cases = [
        ("", None),
        (GOING_ANYONE, Some(BTreeSet::from([1, 2]))),
        ("2", Some(BTreeSet::from([2]))),
    ];
    for (value, picked) in cases {
        let mut filter = PlayerFilter::new(value);
        filter.set_players(&[ran(), ana()]);
        assert_eq!(filter.picked(), picked, "{value:?}");
    }
}

#[test]
fn test_a_missing_players_pick_falls_back_to_everything() {
    let mut filter = PlayerFilter::new("9");
    assert_eq!(filter.set_players(&[ran()]), Pick::FellBack);
    assert_eq!((filter.value(), filter.picked()), ("", None));
    assert_eq!(
        filter.set_players(&[ran()]),
        Pick::Kept,
        "nothing left to fall back from"
    );
}

#[test]
fn test_a_pick_of_a_listed_player_stays() {
    let mut filter = PlayerFilter::default();
    filter.pick("1");
    assert_eq!(filter.set_players(&[ran()]), Pick::Kept);
    assert_eq!(filter.value(), "1");
}
