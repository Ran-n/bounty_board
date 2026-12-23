/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.776600
+ Revised: 	2026/12/21 14:16:46.528713
*/

//! The product list use case (Python's `tests/application/test_products.py`): quiet first read, alerts for new
//! and changed products, the NEW flag, its place in the site check, product pages, release reminders and release
//! day alerts.

use super::world::World;
use crate::recency::Recency;
use bounty_board_alerts::AlertKind;
use bounty_board_core::clock::Clock;
use bounty_board_core::failures::SourceError;
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_products::products::RELEASE_GRACE_DAYS;
use bounty_board_products::testing::product;
use bounty_board_products::{Product, ProductDetails};
use jiff::ToSpan;
use jiff::civil::{Date, date};
use std::collections::BTreeMap;

/// The day after the test clock's start.
const TOMORROW: Date = date(2026, 10, 5);

fn eb05() -> Product {
    Product {
        link: "https://example.test/products/eb05.html".to_owned(),
        title: "EXTRA BOOSTER [EB-05]".to_owned(),
        release_date: None,
        ..product()
    }
}

fn released(on: Date) -> Product {
    Product {
        release_date: Some(on),
        ..product()
    }
}

fn days(n: i64) -> jiff::Span {
    (n * 24).hours()
}

fn stored_quietly(w: &World, products: &[Product]) {
    w.product_source.returns(products);
    w.products.read().unwrap();
}

#[test]
fn test_first_read_stores_everything_without_alerts() {
    let w = World::new();
    w.product_source.returns(&[product(), eb05()]);
    let update = w.products.read().unwrap();
    assert!(update.alerts.is_empty() && update.found == 2 && update.problem.is_none());
    let titles: Vec<String> = w
        .products
        .listing()
        .unwrap()
        .into_iter()
        .map(|v| v.product.title)
        .collect();
    assert_eq!(titles, [product().title, eb05().title]);
}

#[test]
fn test_announced_products_alert_and_show_as_new() {
    let w = World::new();
    stored_quietly(&w, &[product()]);
    w.clock.advance(6.hours());
    w.product_source.returns(&[product(), eb05()]);
    let update = w.products.read().unwrap();
    let kinds: Vec<AlertKind> = update.alerts.iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [AlertKind::NewProduct]);
    assert!(
        update.alerts[0].link == eb05().link && update.alerts[0].headline.contains(&eb05().title)
    );
    let views: BTreeMap<String, _> = w
        .products
        .listing()
        .unwrap()
        .into_iter()
        .map(|v| (v.product.title.clone(), v))
        .collect();
    assert!(!views[&product().title].is_new(w.clock.now()));
    assert!(views[&eb05().title].is_new(w.clock.now()));
    w.clock.advance(days(8));
    assert!(!views[&eb05().title].is_new(w.clock.now()));
}

#[test]
fn test_changed_release_date_alerts_and_shows_as_changed() {
    let w = World::new();
    stored_quietly(&w, &[product()]);
    w.clock.advance(6.hours());
    w.product_source.returns(&[released(date(2026, 12, 4))]);
    let alerts = w.products.read().unwrap().alerts;
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].kind, AlertKind::ProductChanged);
    assert!(
        alerts[0]
            .detail
            .contains("Release date: 20 Nov 2026 → 04 Dec 2026"),
        "{}",
        alerts[0].detail
    );
    let views = w.products.listing().unwrap();
    assert_eq!(views.len(), 1);
    let now = w.clock.now();
    assert!(views[0].is_changed(now) && views[0].last_changed_at == Some(now));
    let fields: Vec<String> = w
        .products
        .changes(views[0].id)
        .unwrap()
        .into_iter()
        .map(|(_, c)| c.field)
        .collect();
    assert_eq!(fields, ["release_date"]);
}

#[test]
fn test_unchanged_list_is_quiet() {
    let w = World::new();
    stored_quietly(&w, &[product()]);
    assert!(w.products.read().unwrap().alerts.is_empty());
}

#[test]
fn test_alert_switches_are_followed() {
    let w = World::new();
    stored_quietly(&w, &[product()]);
    w.update(|s| {
        s.alerts.new_products = false;
        s.alerts.changes = false;
    });
    let dearer = Product {
        price: "USD $5.49 per pack".to_owned(),
        ..product()
    };
    w.product_source.returns(&[dearer, eb05()]);
    let update = w.products.read().unwrap();
    assert!(update.alerts.is_empty() && update.found == 2);
    assert_eq!(
        w.products.listing().unwrap().len(),
        2,
        "still stored and listed"
    );
}

#[test]
fn test_unreadable_list_is_a_problem_not_a_crash() {
    let w = World::new();
    w.product_source
        .fails(SourceError::Unreachable("products down".to_owned()));
    let update = w.products.read().unwrap();
    assert!(update.alerts.is_empty());
    let said = "Product list: Couldn't reach the One Piece site. Check the internet connection and try again in a while.";
    assert_eq!(update.problem_text(), said);
    assert!(
        w.products
            .problem()
            .starts_with("Couldn't reach the One Piece site")
    );
    assert!(w.products.listing().unwrap().is_empty());
}

#[test]
fn test_empty_listing_has_nothing_new() {
    let w = World::new();
    assert!(w.products.listing().unwrap().is_empty());
}

// ------------------------------------------------------------------ in the site check

fn checked_once(w: &World) {
    w.site.pages(&[page(REG_URL)]);
    w.site.regionals(REG_URL, &[regional()]);
    w.product_source.returns(&[product()]);
    w.run_check();
}

#[test]
fn test_check_reads_products_and_sends_their_alerts_with_the_rest() {
    let w = World::new();
    checked_once(&w);
    assert_eq!(w.product_source.reads(), 1);
    assert!(
        !w.kinds().contains(&"new_product".to_owned()),
        "first read: quiet"
    );
    w.clock.advance(7.hours());
    w.product_source.returns(&[product(), eb05()]);
    let report = w.run_check();
    assert!(report.outcome.ok && report.outcome.alerts == 1);
    assert_eq!(w.kinds()[0], "new_product");
}

#[test]
fn test_product_alerts_go_out_when_the_event_list_is_down() {
    let w = World::new();
    checked_once(&w);
    w.clock.advance(7.hours());
    w.site
        .pages_fail(SourceError::Unreachable("site down".to_owned()));
    w.product_source.returns(&[product(), eb05()]);
    assert!(!w.run_check().outcome.ok);
    assert_eq!(w.kinds()[0], "new_product");
}

#[test]
fn test_product_alerts_go_out_with_a_layout_warning() {
    let w = World::new();
    checked_once(&w);
    w.clock.advance(7.hours());
    w.site
        .pages_fail(SourceError::Layout("no cards".to_owned()));
    w.product_source.returns(&[product(), eb05()]);
    w.run_check();
    let mut newest = w.kinds()[..2].to_vec();
    newest.sort();
    assert_eq!(newest, ["new_product", "site_warning"]);
}

#[test]
fn test_unreadable_products_are_reported_in_the_check() {
    let w = World::new();
    checked_once(&w);
    w.clock.advance(7.hours());
    w.product_source
        .fails(SourceError::Unreachable("products down".to_owned()));
    let report = w.run_check();
    let said = "Product list: Couldn't reach the One Piece site. Check the internet connection and try again in a while.";
    assert!(
        report.outcome.ok && report.outcome.error.contains(said),
        "{report:?}"
    );
}

#[test]
fn test_an_old_product_turning_up_late_is_stored_quietly() {
    let w = World::new();
    stored_quietly(&w, &[product()]);
    w.clock.advance(6.hours());
    let late = Product {
        link: "https://example.test/products/st12.php".to_owned(),
        title: "[ST-12]".to_owned(),
        release_date: Some(date(2024, 3, 15)),
        ..product()
    };
    let put_up_long_ago = Product {
        listed_on: Some(date(2026, 8, 20)),
        ..eb05()
    };
    w.product_source
        .returns(&[product(), late, put_up_long_ago]);
    let update = w.products.read().unwrap();
    assert!(update.alerts.is_empty() && update.found == 3);
    let now = w.clock.now();
    assert!(!w.products.listing().unwrap().iter().any(|v| v.is_new(now)));
}

#[test]
fn test_a_product_put_up_since_the_last_read_is_news_even_if_already_out() {
    let w = World::new();
    stored_quietly(&w, &[product()]);
    w.clock.advance(days(3));
    let surprise = Product {
        link: "https://example.test/products/dp12.html".to_owned(),
        title: "Double Pack Set Vol.12".to_owned(),
        release_date: Some(date(2026, 10, 1)),
        listed_on: Some(date(2026, 10, 6)),
        ..product()
    };
    w.product_source.returns(&[product(), surprise.clone()]);
    let alerts = w.products.read().unwrap().alerts;
    assert_eq!(alerts.len(), 1);
    assert!(
        alerts[0].kind == AlertKind::NewProduct && alerts[0].headline.contains(&surprise.title)
    );
}

// ------------------------------------------------------------------ product pages

#[test]
fn test_a_product_page_is_read_once_per_session() {
    let w = World::new();
    let facts = vec![("MSRP".to_owned(), "USD $4.99".to_owned())];
    let details = ProductDetails {
        facts: facts.clone(),
        ..ProductDetails::default()
    };
    w.product_source.details(&eb05().link, Ok(details));
    assert!(w.products.known_details(&eb05().link).is_none());
    assert_eq!(w.products.details(&eb05().link).unwrap().facts, facts);
    assert_eq!(
        Some(w.products.details(&eb05().link).unwrap()),
        w.products.known_details(&eb05().link)
    );
    assert_eq!(w.product_source.inner.pages_read(), [eb05().link]);
}

#[test]
fn test_a_product_page_that_fails_is_tried_again() {
    let w = World::new();
    let link = eb05().link;
    w.product_source
        .details(&link, Err(SourceError::Unreachable("page down".to_owned())));
    assert!(matches!(
        w.products.details(&link),
        Err(SourceError::Unreachable(_))
    ));
    assert!(w.products.known_details(&link).is_none());
    let back = ProductDetails {
        lead: vec!["Back up".to_owned()],
        ..ProductDetails::default()
    };
    w.product_source.details(&link, Ok(back));
    assert_eq!(w.products.details(&link).unwrap().lead, ["Back up"]);
    assert_eq!(w.product_source.inner.pages_read(), [link.clone(), link]);
}

// ------------------------------------------------------------------ release reminders and release day

fn due_kinds(w: &World) -> Vec<AlertKind> {
    w.products
        .due_alerts()
        .unwrap()
        .iter()
        .map(|a| a.kind)
        .collect()
}

#[test]
fn test_reminder_before_release_then_alert_on_the_day_each_sent_once() {
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    let due = w.products.due_alerts().unwrap();
    assert_eq!(due.len(), 1);
    let soon = &due[0];
    assert!(
        soon.kind == AlertKind::ProductReleaseSoon
            && soon.headline.starts_with("SOON (TOMORROW): ")
    );
    assert!(soon.product_id.is_some() && soon.link == product().link);
    w.dispatcher.dispatch(due).unwrap();
    assert!(due_kinds(&w).is_empty());
    w.clock.advance(days(1));
    let due = w.products.due_alerts().unwrap();
    assert_eq!(due.len(), 1);
    assert!(
        due[0].kind == AlertKind::ProductReleased && due[0].headline.starts_with("OUT TODAY: ")
    );
    w.dispatcher.dispatch(due).unwrap();
    assert!(due_kinds(&w).is_empty());
    w.clock.advance(days(1));
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_a_new_release_date_gets_its_own_reminder() {
    let w = World::new();
    w.update(|s| s.release_remind_days_before = 3);
    stored_quietly(&w, &[released(TOMORROW)]);
    w.dispatcher
        .dispatch(w.products.due_alerts().unwrap())
        .unwrap();
    w.clock.advance(5.minutes());
    stored_quietly(&w, &[released(date(2026, 10, 7))]);
    let due = w.products.due_alerts().unwrap();
    assert_eq!(due.len(), 1);
    assert!(due[0].kind == AlertKind::ProductReleaseSoon && due[0].headline.contains("in 3d"));
}

#[test]
fn test_no_reminder_too_early_and_only_the_day_when_set_to_zero() {
    let w = World::new();
    stored_quietly(&w, &[released(date(2026, 10, 6))]);
    assert!(
        due_kinds(&w).is_empty(),
        "2 days ahead, default reminder 1 day before"
    );
    w.update(|s| s.release_remind_days_before = 0);
    w.clock.advance(days(1));
    assert!(due_kinds(&w).is_empty());
    w.clock.advance(days(1));
    assert_eq!(due_kinds(&w), [AlertKind::ProductReleased]);
}

#[test]
fn test_no_release_alerts_when_turned_off_undated_or_already_out() {
    let w = World::new();
    let old = Product {
        link: "https://example.test/products/old.html".to_owned(),
        title: "Old".to_owned(),
        release_date: Some(date(2026, 9, 1)),
        ..product()
    };
    stored_quietly(&w, &[released(TOMORROW), old, eb05()]);
    assert_eq!(due_kinds(&w).len(), 1);
    w.update(|s| s.alerts.product_releases = false);
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_timed_alerts_include_product_releases() {
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    let kinds: Vec<AlertKind> = w.timed.due().unwrap().iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [AlertKind::ProductReleaseSoon]);
}

#[test]
fn regression_a_release_day_missed_because_the_pc_was_off_is_announced_late() {
    // The release day alert only fired when the app ran on that very calendar day, so a PC that was off that day
    // never got it.
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    w.clock.advance(days(2)); // release was yesterday
    assert_eq!(due_kinds(&w), [AlertKind::ProductReleased]);
}

#[test]
fn test_a_late_release_day_alert_is_sent_once() {
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    w.clock.advance(days(2));
    w.dispatcher
        .dispatch(w.products.due_alerts().unwrap())
        .unwrap();
    w.clock.advance(days(1));
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_a_release_day_alert_sent_on_the_day_is_not_sent_again_after() {
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    w.clock.advance(days(1));
    w.dispatcher
        .dispatch(w.products.due_alerts().unwrap())
        .unwrap();
    w.clock.advance(days(2));
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_the_release_day_catch_up_ends_after_its_grace() {
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    w.clock.advance(days(1 + i64::from(RELEASE_GRACE_DAYS) + 1));
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_a_product_first_listed_after_its_release_is_not_announced() {
    let w = World::new();
    w.clock.advance(days(2));
    stored_quietly(&w, &[released(TOMORROW)]);
    assert!(due_kinds(&w).is_empty());
}

#[test]
fn test_a_moved_release_date_gets_a_new_catch_up() {
    let w = World::new();
    stored_quietly(&w, &[released(TOMORROW)]);
    w.clock.advance(days(1));
    w.dispatcher
        .dispatch(w.products.due_alerts().unwrap())
        .unwrap();
    w.clock.advance(1.hour());
    stored_quietly(&w, &[released(date(2026, 10, 4))]);
    assert_eq!(due_kinds(&w), [AlertKind::ProductReleased]);
}

#[test]
fn unit_page_pictures_are_listed_in_the_order_the_pages_were_read() {
    let w = World::new();
    for (link, picture) in [("z", "first"), ("a", "second")] {
        let details = ProductDetails {
            pictures: vec![picture.to_owned()],
            ..ProductDetails::default()
        };
        w.product_source.details(link, Ok(details));
        w.products.details(link).unwrap();
    }
    w.products.details("z").unwrap(); // known already: it keeps its place
    assert_eq!(w.products.page_pictures(), ["first", "second"]);
}
