/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:49.486447
+ Revised: 	2026/12/15 15:19:49.486447
*/

//! The fakes the crates above this one test with: they keep what the database keeps, in its order.

use crate::ports::Prices;
use crate::ports::{ProductSource, ProductStore, Products, TicketPages, TicketPriceStore};
use crate::products::{Product, ProductDetails};
use crate::testing::{
    FakeProductSource, FakeTicketPages, MemoryProductStore, ProductsState, product,
};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::events::FieldChange;
use bounty_board_core::failures::SourceError;
use bounty_board_core::money::TicketPrice;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::start;
use bounty_board_events::ports::{Events, Prizes};
use bounty_board_events::testing::MemoryUow;
use jiff::{SignedDuration, Timestamp};

fn later(minutes: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_mins(minutes))
        .unwrap_or_else(|error| panic!("{error}"))
}

fn tagged(title: &str, tags: &[&str]) -> Product {
    Product {
        title: title.to_owned(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        listed_on: Some(jiff::tz::TimeZone::UTC.to_datetime(start()).date()),
        ..product()
    }
}

#[test]
fn unit_products_are_stored_with_their_tags_once_changes_and_news() -> Result<(), StoreError> {
    let mut store = MemoryProductStore::default();
    assert_eq!(store.last_read()?, None);
    let added = Diff {
        added: vec![tagged("A", &["X", "Y", "X"]), tagged("B", &[])],
        ..Diff::default()
    };
    let news = [(product().link, "A".to_owned())];
    store.apply_diff(&added, start(), &news)?;
    let stored = store.stored()?;
    assert_eq!(stored[0].product.tags, ["X", "Y"]);
    assert_eq!(
        stored[0].product.listed_on, None,
        "the listing day isn't stored"
    );
    let renamed = Diff {
        matched: vec![Match {
            key: 2,
            value: tagged("B2", &["Z"]),
            changes: vec![FieldChange::new("title", "B", "B2")],
            restored: false,
        }],
        ..Diff::default()
    };
    store.apply_diff(&renamed, later(3), &[])?;
    the_rename_is_tracked(&mut store)?;
    let unknown = Diff {
        matched: vec![Match {
            key: 9,
            ..renamed.matched[0].clone()
        }],
        ..Diff::default()
    };
    assert!(matches!(
        store.apply_diff(&unknown, later(4), &[]),
        Err(StoreError::Missing(_))
    ));
    Ok(())
}

fn the_rename_is_tracked(store: &mut MemoryProductStore) -> Result<(), StoreError> {
    let tracked = store.tracked()?;
    assert!(tracked[0].announced && !tracked[1].announced);
    assert_eq!(
        (tracked[0].last_changed_at, tracked[1].last_changed_at),
        (None, Some(later(3)))
    );
    assert_eq!(tracked[1].product.title, "B2");
    assert_eq!(store.last_read()?, Some(later(3)));
    assert_eq!(store.last_change(2, "title")?, Some(later(3)));
    assert_eq!(store.last_change(2, "price")?, None);
    assert_eq!(store.changes(2)?.len(), 1);
    Ok(())
}

#[test]
fn unit_a_transaction_reaches_every_store_of_the_state() -> Result<(), StoreError> {
    let world = MemoryUow::new(ProductsState::default());
    let mut work = world.begin()?;
    let price = TicketPrice {
        money: None,
        checked_at: start(),
    };
    work.prices().put(1, &price)?;
    assert!(work.events().regionals()?.is_empty());
    assert!(work.prizes().all()?.is_empty());
    assert!(work.products().stored()?.is_empty());
    work.commit()?;
    let mut state = world.state();
    assert_eq!(state.prices.all()?.get(&1), Some(&price));
    Ok(())
}

#[test]
fn unit_the_fake_sources_answer_what_they_were_given() {
    let site = FakeProductSource::default();
    assert_eq!(site.fetch_products().ok(), Some(Vec::new()));
    site.returns(Err(SourceError::Layout("redesigned".to_owned())));
    assert!(site.fetch_products().is_err());
    assert_eq!(site.reads(), 2);
    let details = ProductDetails {
        lead: vec!["Lead".to_owned()],
        ..ProductDetails::default()
    };
    site.details
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert("https://x.test/a".to_owned(), Ok(details.clone()));
    assert_eq!(site.fetch_details("https://x.test/a").ok(), Some(details));
    assert_eq!(
        site.fetch_details("https://x.test/b").ok(),
        Some(ProductDetails::default())
    );
    assert_eq!(site.pages_read(), ["https://x.test/a", "https://x.test/b"]);
    let pages = FakeTicketPages::default();
    pages.set("https://t.test/a", "Price €5");
    pages.declare_currency("EUR");
    assert_eq!(
        pages.read("https://t.test/a").map(|p| p.currency).ok(),
        Some("EUR".to_owned())
    );
    pages.clear();
    assert!(pages.read("https://t.test/a").is_err());
    assert_eq!(pages.reads().len(), 2);
}
