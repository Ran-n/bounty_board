/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.194810
+ Revised: 	2026/12/15 20:24:18.194810
*/

//! `tests/application/test_alert_pictures.py`: alerts about a tournament page carry its best prize picture;
//! alerts with their own picture, or about no page, are left alone.

use super::world::{World, about_regional};
use crate::alert::{Alert, AlertKind};
use crate::dispatch::PictureFinder;
use crate::pictures::AlertPictures;
use crate::text::AlertText;
use bounty_board_core::testing::{EVENTS_URL, REG_URL};
use bounty_board_events::prizes::PrizeTier;
use bounty_board_products::testing::product;

/// The fake page's champion prize picture (`bounty_board_events::testing::PICTURES`).
const PLAYMAT: &str = "https://img.test/playmat.webp";

fn about_page(url: &str) -> Alert {
    Alert {
        page_url: Some(url.to_owned()),
        ..Alert::new(AlertKind::EventChanged, "CHANGED", "detail")
    }
}

#[test]
fn test_tournament_and_page_alerts_carry_the_champions_prize() {
    let world = World::new();
    let regional_id = world.tournament();
    world
        .dispatcher
        .dispatch(vec![about_regional(regional_id)])
        .unwrap();
    world
        .dispatcher
        .dispatch(vec![about_page(REG_URL)])
        .unwrap();
    let sent = world.notifier.sent();
    let images: Vec<&str> = sent[sent.len() - 2..]
        .iter()
        .map(|m| m.image.as_str())
        .collect();
    assert_eq!(images, [PLAYMAT, PLAYMAT]);
}

#[test]
fn test_a_page_without_a_matching_prize_shows_its_first_picture() {
    let world = World::new();
    *world.prizes.lock().unwrap() = vec![PrizeTier::new("Champion", &["Trophy"])];
    let regional_id = world.tournament();
    let pictured = AlertPictures::new(world.uow.clone())
        .add(vec![about_regional(regional_id)])
        .unwrap();
    assert_eq!(pictured[0].image, PLAYMAT); // the gallery's first, not claimed by any prize now
}

#[test]
fn test_alerts_with_their_own_picture_or_about_no_page_are_left_alone() {
    let world = World::new();
    world.tournament();
    let pictures = AlertPictures::new(world.uow.clone());
    let (own, unrelated) = (
        AlertText::shared().new_product(&product()),
        AlertText::shared().test(),
    );
    let both = vec![own.clone(), unrelated.clone()];
    assert_eq!(pictures.add(both.clone()).unwrap(), both);
    assert_eq!(
        pictures.add(vec![about_regional(999)]).unwrap()[0].image,
        ""
    );
    assert_eq!(
        pictures.add(vec![about_page(EVENTS_URL)]).unwrap()[0].image,
        ""
    );
}

#[test]
fn unit_a_store_that_fails_fails_the_pictures() {
    let world = World::new();
    let failure = bounty_board_core::store::StoreError::Failed("locked".to_owned());
    world.uow.fail_with(Some(failure.clone()));
    let pictures = AlertPictures::new(world.uow.clone());
    assert_eq!(pictures.add(vec![about_regional(1)]), Err(failure));
}

#[test]
fn unit_in_a_batch_only_the_alerts_without_a_picture_get_one() {
    let world = World::new();
    let regional_id = world.tournament();
    let own = AlertText::shared().new_product(&product());
    let pictured = AlertPictures::new(world.uow.clone())
        .add(vec![own.clone(), about_regional(regional_id)])
        .unwrap();
    assert_eq!(
        (pictured[0].image.as_str(), pictured[1].image.as_str()),
        (own.image.as_str(), PLAYMAT)
    );
}
