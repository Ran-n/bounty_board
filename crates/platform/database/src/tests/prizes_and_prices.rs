/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.952534
+ Revised: 	2026/12/16 04:46:16.952534
*/

//! Prize tables and pictures per page, ticket prices per tournament.

use super::{Scratch, assert_integrity, committed, failing, ok, seed, t0, t1};
use bounty_board_core::money::{Money, TicketPrice};
use bounty_board_core::testing::{REG_URL, regional};
use bounty_board_events::ports::Prizes;
use bounty_board_events::prizes::{PrizePicture, PrizeTier};
use bounty_board_products::ports::Prices;
use std::collections::BTreeMap;

fn table() -> Vec<PrizeTier> {
    vec![
        PrizeTier::new("Participation", &["Booster x6", "Event Pack x1"]),
        PrizeTier::new("Champion", &["Playmat"]),
    ]
}

#[test]
fn test_prizes_round_trip_in_order_and_replace() {
    let scratch = Scratch::new();
    seed(&scratch, &[regional()]);
    committed(&scratch, |work| {
        ok(work.prizes().replace(REG_URL, &table()))
    });
    let top8 = vec![PrizeTier::new("Top 8", &["Promo"])];
    committed(&scratch, |work| {
        assert_eq!(
            ok(work.prizes().all()),
            BTreeMap::from([(REG_URL.to_owned(), table())])
        );
        ok(work.prizes().replace(REG_URL, &top8));
    });
    assert_eq!(
        ok(scratch.work().prizes().all()),
        BTreeMap::from([(REG_URL.to_owned(), top8)])
    );
}

#[test]
fn test_prizes_need_a_known_page() {
    let scratch = Scratch::new();
    let error = failing(&scratch, |work| {
        work.prizes().replace("https://unknown.test/page", &table())
    });
    assert_integrity(&error);
}

#[test]
fn test_prizes_go_with_their_page() {
    let scratch = Scratch::new();
    seed(&scratch, &[regional()]);
    committed(&scratch, |work| {
        ok(work.prizes().replace(REG_URL, &table()))
    });
    let raw = scratch.raw();
    raw.execute_batch("DELETE FROM regional; DELETE FROM event_page;")
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(scratch.count("SELECT COUNT(*) FROM prize_item"), 0);
}

#[test]
fn test_prize_pictures_round_trip_in_order_and_replace() {
    let scratch = Scratch::new();
    seed(&scratch, &[regional()]);
    let gallery = vec![
        PrizePicture::new("Playmat", &["https://i/1", "https://i/2"]),
        PrizePicture::new("Sleeve", &["https://i/3"]),
    ];
    committed(&scratch, |work| {
        ok(work.prizes().replace_pictures(REG_URL, &gallery))
    });
    committed(&scratch, |work| {
        assert_eq!(
            ok(work.prizes().pictures()),
            BTreeMap::from([(REG_URL.to_owned(), gallery)])
        );
        ok(work.prizes().replace_pictures(REG_URL, &[]));
    });
    assert_eq!(ok(scratch.work().prizes().pictures()), BTreeMap::new());
}

#[test]
fn test_ticket_prices_put_and_replace() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    let auto = TicketPrice {
        money: Some(Money::new(3800, "EUR")),
        checked_at: t0(),
    };
    let unknown = TicketPrice {
        money: None,
        checked_at: t1(),
    };
    committed(&scratch, |work| ok(work.prices().put(rid, &auto)));
    committed(&scratch, |work| {
        assert_eq!(ok(work.prices().all()), BTreeMap::from([(rid, auto)]));
        ok(work.prices().put(rid, &unknown));
    });
    assert_eq!(
        ok(scratch.work().prices().all()),
        BTreeMap::from([(rid, unknown)])
    );
}

#[test]
fn test_ticket_price_amount_and_currency_go_together() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    let mut work = scratch.work();
    let refused = work
        .writing()
        .and_then(|connection| {
            connection
                .execute(
                    "INSERT INTO ticket_price (regional_id, amount_minor, currency, checked_at) \
                     VALUES (?1, 3800, NULL, '2026-10-01 12:00:00.000000')",
                    [rid],
                )
                .map_err(crate::errors::failed)
        })
        .expect_err("an amount needs its currency");
    assert_integrity(&refused);
}

#[test]
fn unit_a_price_with_an_empty_currency_is_shown_as_none() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    scratch
        .raw()
        .execute(
            "INSERT INTO ticket_price (regional_id, amount_minor, currency, checked_at) \
             VALUES (?1, 3800, '', '2026-10-01 12:00:00')",
            [rid],
        )
        .unwrap_or_else(|error| panic!("{error}"));
    let price = ok(scratch.work().prices().all())[&rid].clone();
    assert_eq!(
        price,
        TicketPrice {
            money: None,
            checked_at: t0()
        }
    );
}

#[test]
fn test_ticket_prices_go_with_their_regional() {
    let scratch = Scratch::new();
    let [rid] = seed(&scratch, &[regional()])[..] else {
        panic!("one tournament")
    };
    let price = TicketPrice {
        money: Some(Money::new(100, "EUR")),
        checked_at: t0(),
    };
    committed(&scratch, |work| ok(work.prices().put(rid, &price)));
    scratch
        .raw()
        .execute("DELETE FROM regional", [])
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(scratch.count("SELECT COUNT(*) FROM ticket_price"), 0);
}
