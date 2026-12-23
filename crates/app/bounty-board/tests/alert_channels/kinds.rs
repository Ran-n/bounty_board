/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:56:27.721478
+ Revised: 	2026/12/21 21:34:46.089163
*/

//! One alert of each kind, built by the model's own words (`AlertText`) from the fakes' event page, tournament,
//! store event and product, as a check would build it. The match has no catch-all: a kind added to the model fails to
//! compile here until it has an alert, and a test on every channel.

use bounty_board_alerts::{
    Alert, AlertKind, AlertText, AutoEntryOutcome, Restored, Timing, Tournament,
};
use bounty_board_core::events::FieldChange;
use bounty_board_core::testing::{REG_URL, page, regional, start};
use bounty_board_products::testing::product;
use bounty_board_stores::store_events::StoreEvent;
use bounty_board_stores::testing::store_event;
use jiff::civil::date;

fn changed(field: &str) -> Vec<FieldChange> {
    vec![FieldChange::new(field, "old value", "new value")]
}

fn cancelled() -> StoreEvent {
    StoreEvent {
        cancelled: true,
        ..store_event(3)
    }
}

/// The alert of `kind`, with a link of its own unless the kind has none.
pub fn alert_of(kind: AlertKind) -> Alert {
    let words = AlertText::shared();
    match kind {
        AlertKind::NewEvent
        | AlertKind::EventChanged
        | AlertKind::EventRemoved
        | AlertKind::Summary
        | AlertKind::SiteWarning
        | AlertKind::Test => about_pages(&words, kind),
        AlertKind::NewRegional
        | AlertKind::RegionalChanged
        | AlertKind::RegionalRemoved
        | AlertKind::Reminder
        | AlertKind::RegistrationOpening => about_a_tournament(&words, kind),
        AlertKind::NewStoreEvent
        | AlertKind::StoreEventChanged
        | AlertKind::StoreEventCancelled
        | AlertKind::StoreEventRemoved
        | AlertKind::StoreReminder
        | AlertKind::StoreRegistrationOpening
        | AlertKind::AutoEntry => about_a_store_event(&words, kind),
        AlertKind::NewProduct
        | AlertKind::ProductChanged
        | AlertKind::ProductReleaseSoon
        | AlertKind::ProductReleased => about_a_product(&words, kind),
    }
}

fn today() -> jiff::civil::Date {
    date(2026, 10, 4)
}

fn about_pages(words: &AlertText<'_>, kind: AlertKind) -> Alert {
    let page = page(REG_URL);
    match kind {
        AlertKind::NewEvent => words.new_event(&page, Some(&["Elx, Spain".to_owned()])),
        AlertKind::EventChanged => words.event_changed(&page, &changed("period")),
        AlertKind::EventRemoved => words.event_removed(&page, today()),
        AlertKind::Summary => {
            let upcoming = [(regional(), "Regional".to_owned())];
            words.summary(std::slice::from_ref(&page), &upcoming)
        }
        AlertKind::SiteWarning => words.site_warning("the site lists no events"),
        _ => words.test(),
    }
}

fn about_a_tournament(words: &AlertText<'_>, kind: AlertKind) -> Alert {
    let found = regional();
    let tournament = Tournament::regional(1, &found);
    match kind {
        AlertKind::NewRegional => words.new_regional(&tournament),
        AlertKind::RegionalChanged => {
            words.regional_changed(&tournament, &changed("venue"), Restored::No)
        }
        AlertKind::RegionalRemoved => words.regional_removed(&tournament, today()),
        AlertKind::Reminder => words.reminder(&tournament, 3),
        _ => words.registration_opening(&tournament, start()),
    }
}

fn about_a_store_event(words: &AlertText<'_>, kind: AlertKind) -> Alert {
    let event = store_event(3);
    match kind {
        AlertKind::NewStoreEvent => words.new_store_event(&event),
        AlertKind::StoreEventChanged => {
            words.store_event_changed(&event, &changed("address"), Restored::No)
        }
        AlertKind::StoreEventCancelled => {
            words.store_event_changed(&cancelled(), &changed("cancelled"), Restored::No)
        }
        AlertKind::StoreEventRemoved => words.store_event_removed(&event),
        AlertKind::StoreReminder => words.store_reminder(&event, 1),
        AlertKind::StoreRegistrationOpening => words.store_registration_opening(&event),
        _ => {
            let lines = ["ana entered".to_owned()];
            let outcome = AutoEntryOutcome {
                lines: &lines,
                player_ids: &[1],
                timing: Timing::OnTime,
            };
            words.auto_entry(&event, &outcome)
        }
    }
}

fn about_a_product(words: &AlertText<'_>, kind: AlertKind) -> Alert {
    let sold = product();
    match kind {
        AlertKind::NewProduct => words.new_product(&sold),
        AlertKind::ProductChanged => words.product_changed(&sold, &changed("price")),
        AlertKind::ProductReleaseSoon => words.product_release_soon(5, &sold, 1),
        _ => words.product_released(5, &sold),
    }
}
