/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:55:02.859228
+ Revised: 	2026/12/23 15:00:15.831752
*/

//! The option filter: the ported chip filter cases of `tests/ui/test_types_players_prizes.py`, and the words and
//! ticks of the checklist.

use crate::option_filter::{OptionFilter, Ticked, Toggle};
use bounty_board_i18n::Translator;
use proptest::prelude::*;

fn filter(saved: Option<&[&str]>, options: &[&str]) -> OptionFilter {
    let owned = |texts: &[&str]| {
        texts
            .iter()
            .map(|&text| text.to_owned())
            .collect::<Vec<_>>()
    };
    let mut filter = OptionFilter::new(saved.map(owned).as_deref());
    filter.set_options(owned(options));
    filter
}

#[test]
fn test_chip_filter_all_none_and_back() {
    let mut chips = filter(None, &["A", "B"]);
    assert_eq!((chips.selected(), chips.saved()), (vec!["A", "B"], None));
    chips.toggle(Toggle::Option("B"));
    assert_eq!(chips.selected(), ["A"]);
    assert_eq!(chips.saved(), Some(vec!["A".to_owned()]));
    // Every option picked again is "all", so new options show up too.
    chips.toggle(Toggle::Option("B"));
    assert_eq!(chips.saved(), None);
    chips.toggle(Toggle::All);
    assert_eq!((chips.selected(), chips.saved()), (vec![], Some(vec![])));
    chips.toggle(Toggle::All);
    assert_eq!(chips.saved(), None);
}

#[test]
fn test_chip_filter_ignores_saved_options_that_no_longer_exist() {
    let chips = filter(Some(&["Gone", "A"]), &["A", "B"]);
    assert_eq!(chips.selected(), ["A"]);
    assert!(chips.shows("A") && !chips.shows("B") && !chips.shows("Gone"));
    let saved = chips.saved().expect("an explicit pick");
    assert_eq!(saved, ["A", "Gone"], "kept for when it returns");
}

#[test]
fn unit_the_toggles_say_what_is_picked() {
    let all = filter(None, &["A", "B"]);
    assert!(all.is_on(Toggle::All) && all.is_on(Toggle::Option("A")));
    assert_eq!(all.ticked(Toggle::All), Ticked::Yes);
    let some = filter(Some(&["A"]), &["A", "B"]);
    assert!(!some.is_on(Toggle::All) && !some.is_on(Toggle::Option("B")));
    assert_eq!(some.ticked(Toggle::All), Ticked::Partly);
    assert_eq!(some.ticked(Toggle::Option("A")), Ticked::Yes);
    assert_eq!(some.ticked(Toggle::Option("B")), Ticked::No);
    assert_eq!(filter(Some(&[]), &["A"]).ticked(Toggle::All), Ticked::No);
}

#[test]
fn unit_a_toggle_is_found_by_its_key() {
    for toggle in [Toggle::All, Toggle::Option("A")] {
        assert_eq!(Toggle::of(toggle.key()), toggle);
    }
}

#[test]
fn unit_the_summary_is_all_none_the_one_or_how_many() {
    let cases: [(Option<&[&str]>, &str); 5] = [
        (None, "All"),
        (Some(&["A", "B", "C"]), "All"),
        (Some(&[]), "None"),
        (Some(&["B"]), "<B>"),
        (Some(&["A", "C"]), "2 of 3"),
    ];
    for (saved, expected) in cases {
        let filter = filter(saved, &["A", "B", "C"]);
        let summary = filter.summary(&Translator::bundled(), |option| format!("<{option}>"));
        assert_eq!(summary, expected);
        assert_eq!(filter.options().len(), 3);
    }
}

proptest! {
    #[test]
    fn property_toggling_an_option_twice_shows_the_same_options(
        picked in proptest::collection::btree_set(0usize..5, 0..5), option in 0usize..5,
    ) {
        let names = ["a", "b", "c", "d", "e"];
        let saved: Vec<&str> = picked.iter().map(|at| names[*at]).collect();
        let mut filter = filter(Some(&saved), &names);
        let before: Vec<String> = filter.selected().into_iter().map(str::to_owned).collect();
        filter.toggle(Toggle::Option(names[option]));
        prop_assert_ne!(filter.shows(names[option]), before.contains(&names[option].to_owned()));
        filter.toggle(Toggle::Option(names[option]));
        prop_assert_eq!(filter.selected(), before);
    }
}

/// "All" clicked before anything was listed was saved as "none", and hid what was listed later.
#[test]
fn regression_all_clicked_with_nothing_on_offer_changes_nothing() {
    let mut filter = OptionFilter::new(None);
    filter.toggle(Toggle::All);
    assert_eq!(filter.saved(), None);
}
