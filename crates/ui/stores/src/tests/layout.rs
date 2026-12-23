/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:54:52.988982
+ Revised: 	2026/12/21 03:12:51.897760
*/

//! Where the tab's parts are drawn, measured on a real window: what once was out of place.

use super::{pages::Found, rendered::listed};
use bounty_board_ui_shared::harness::{Appearance, State};

/// The right edge of the count, the count's top and the list's top, in Spanish on the narrowest window.
fn status_places(found: Found) -> [f64; 3] {
    let app = found.open();
    app.resize(760.0, 820.0);
    app.look("gruvbox", Appearance::Dark, "es");
    let state = app.wait_for("the count in Spanish", |state| {
        state.page()["count"]
            .as_str()
            .is_some_and(|count| count.contains("eventos"))
    });
    let place = |name: &str| state.whole(name).unwrap_or_else(|| panic!("no {name}"));
    let (count, list) = (place("stores-count"), place("stores-list"));
    app.close();
    [count.left + count.width, count.top, list.top]
}

/// In Spanish on a narrow window, "Buscando en TCG+…" pushed the count onto a line of its own, at the left, and the list
/// down with it for as long as TCG+ was searched.
#[test]
fn regression_the_count_and_the_list_stay_put_while_tcg_plus_is_searched() {
    let (listed, searching) = (
        status_places(Found::Listed),
        status_places(Found::Searching),
    );
    assert_eq!(listed, searching);
}

fn left(state: &State, name: &str) -> f64 {
    state
        .whole(name)
        .unwrap_or_else(|| panic!("no {name}"))
        .left
}

/// A card's store name stood 6 px to the right of the lines and buttons under it.
#[test]
fn regression_a_cards_store_link_lines_up_with_the_lines_under_it() {
    let app = listed();
    let state = app.state();
    for id in [1, 2] {
        let link = left(&state, &format!("store-{id}-words"));
        for under in ["address", "tcg-plus"] {
            let under = format!("event-{id}-{under}");
            assert!(
                (link - left(&state, &under)).abs() < 0.5,
                "store-{id}'s words at {link}, {under} at {}",
                left(&state, &under)
            );
        }
    }
    app.close();
}
