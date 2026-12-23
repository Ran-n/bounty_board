/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:28.402555
+ Revised: 	2026/12/15 15:19:28.402555
*/

//! `tests/domain/test_prizes.py`.

use crate::prizes::{
    PRIZES_FIELD, PrizePicture, PrizeTier, cover, describe, headline, pictures_for, prize_change,
    unmatched,
};
use bounty_board_core::events::FieldChange;

fn tier(label: &str, items: &[&str]) -> PrizeTier {
    PrizeTier::new(label, items)
}

fn picture(caption: &str, urls: &[&str]) -> PrizePicture {
    PrizePicture::new(caption, urls)
}

#[test]
fn test_headline_is_the_champions_first_item() {
    let table = [
        tier("Participation", &["Booster x6"]),
        tier("Champion", &["Playmat", "Card set"]),
    ];
    assert_eq!(headline(&table), "Champion: Playmat");
}

#[test]
fn test_headline_skips_empty_tiers_and_handles_no_table() {
    let table = [tier("Top 8", &["Promo"]), tier("Champion", &[])];
    assert_eq!(headline(&table), "Top 8: Promo");
    assert_eq!(headline(&[]), "");
}

#[test]
fn test_pictures_match_items_despite_counts_spacing_and_notes() {
    let gallery = [
        picture("Promotion Playmat -Regional 26-27 Champion", &["mat.webp"]),
        picture("Event Pack Vol.9", &["pack.webp", "card.webp"]),
        picture("CS26-27 Top 16 OP15-109 Nico Robin", &["robin.webp"]),
    ];
    assert_eq!(
        pictures_for("Promotion Playmat -Regional 26-27 Champion- x1", &gallery),
        ["mat.webp"]
    );
    assert_eq!(
        pictures_for("Event Pack Vol. 9 x1", &gallery),
        ["pack.webp", "card.webp"]
    );
    assert_eq!(
        pictures_for("CS26-27 Top 16 OP15-109 Nico Robinx1", &gallery),
        ["robin.webp"]
    );
    assert!(
        pictures_for(
            "OPCG Booster Pack x6 *Which booster pack may vary",
            &gallery
        )
        .is_empty()
    );
}

#[test]
fn test_cover_is_the_highest_placing_prize_with_a_picture() {
    let gallery = [
        picture("Event Pack", &["pack.webp"]),
        picture("Playmat", &["mat.webp", "mat2.webp"]),
    ];
    let table = [
        tier("Top 8", &["Event Pack x1"]),
        tier("Champion", &["Trophy", "Playmat x1"]),
    ];
    assert_eq!(cover(&table, &gallery), "mat.webp");
    let without = [
        tier("Top 8", &["Event Pack"]),
        tier("Champion", &["Trophy"]),
    ];
    assert_eq!(cover(&without, &gallery), "pack.webp");
}

#[test]
fn test_cover_falls_back_to_the_first_picture_or_none() {
    let gallery = [
        picture("Featured cards", &[]),
        picture("Featured cards", &["b.webp"]),
    ];
    assert_eq!(cover(&[tier("Champion", &["Trophy"])], &gallery), "b.webp");
    assert_eq!(cover(&[], &[]), "");
}

#[test]
fn test_unmatched_pictures_are_the_ones_no_item_claims() {
    let table = [tier("Champion", &["Playmat x1"])];
    let gallery = [
        picture("Playmat", &["a"]),
        picture("Featured cards", &["b"]),
    ];
    assert_eq!(
        unmatched(&table, &gallery),
        [picture("Featured cards", &["b"])]
    );
}

#[test]
fn test_describe_lists_tiers_champion_first() {
    let table = [
        tier("Top 8", &["Pack x2"]),
        tier("Champion", &["Playmat", "Sleeves"]),
    ];
    assert_eq!(
        describe(&table),
        "Champion: Playmat, Sleeves | Top 8: Pack x2"
    );
    assert_eq!(describe(&[]), "");
}

#[test]
fn test_prize_change_only_when_the_table_differs() {
    let old = [tier("Champion", &["Playmat"])];
    let new = [tier("Champion", &["Playmat", "Trophy"])];
    assert_eq!(prize_change(&old, &old), None);
    assert_eq!(
        prize_change(&old, &new),
        Some(FieldChange::new(
            PRIZES_FIELD,
            "Champion: Playmat",
            "Champion: Playmat, Trophy"
        ))
    );
}

/// An empty comparison key prefixes every item: such pictures counted as claimed and were never shown.
#[test]
fn regression_a_picture_whose_caption_has_no_letters_is_shown_after_the_table() {
    let table = [tier("Champion", &["Playmat x1"])];
    let gallery = [picture("*see note", &["a"]), picture("優勝", &["b"])];
    assert_eq!(unmatched(&table, &gallery), gallery);
}
