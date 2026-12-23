/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:56:28.558713
+ Revised: 	2026/12/21 20:56:28.558713
*/

//! Every alert kind on Telegram: a message with the alert's words and link, or, for an alert with a picture (the
//! products'), the saved picture with the alert as its caption.

use super::{Channel, delivered};
use bounty_board_alerts::AlertKind;

#[test]
fn test_new_event_alert_reaches_telegram() {
    delivered(AlertKind::NewEvent, Channel::Telegram);
}

#[test]
fn test_event_changed_alert_reaches_telegram() {
    delivered(AlertKind::EventChanged, Channel::Telegram);
}

#[test]
fn test_event_removed_alert_reaches_telegram() {
    delivered(AlertKind::EventRemoved, Channel::Telegram);
}

#[test]
fn test_new_regional_alert_reaches_telegram() {
    delivered(AlertKind::NewRegional, Channel::Telegram);
}

#[test]
fn test_regional_changed_alert_reaches_telegram() {
    delivered(AlertKind::RegionalChanged, Channel::Telegram);
}

#[test]
fn test_regional_removed_alert_reaches_telegram() {
    delivered(AlertKind::RegionalRemoved, Channel::Telegram);
}

#[test]
fn test_reminder_alert_reaches_telegram() {
    delivered(AlertKind::Reminder, Channel::Telegram);
}

#[test]
fn test_registration_opening_alert_reaches_telegram() {
    delivered(AlertKind::RegistrationOpening, Channel::Telegram);
}

#[test]
fn test_new_store_event_alert_reaches_telegram() {
    delivered(AlertKind::NewStoreEvent, Channel::Telegram);
}

#[test]
fn test_store_event_changed_alert_reaches_telegram() {
    delivered(AlertKind::StoreEventChanged, Channel::Telegram);
}

#[test]
fn test_store_event_cancelled_alert_reaches_telegram() {
    delivered(AlertKind::StoreEventCancelled, Channel::Telegram);
}

#[test]
fn test_store_event_removed_alert_reaches_telegram() {
    delivered(AlertKind::StoreEventRemoved, Channel::Telegram);
}

#[test]
fn test_store_reminder_alert_reaches_telegram() {
    delivered(AlertKind::StoreReminder, Channel::Telegram);
}

#[test]
fn test_store_registration_opening_alert_reaches_telegram() {
    delivered(AlertKind::StoreRegistrationOpening, Channel::Telegram);
}

#[test]
fn test_auto_entry_alert_reaches_telegram() {
    delivered(AlertKind::AutoEntry, Channel::Telegram);
}

#[test]
fn test_new_product_alert_reaches_telegram() {
    delivered(AlertKind::NewProduct, Channel::Telegram);
}

#[test]
fn test_product_changed_alert_reaches_telegram() {
    delivered(AlertKind::ProductChanged, Channel::Telegram);
}

#[test]
fn test_product_release_soon_alert_reaches_telegram() {
    delivered(AlertKind::ProductReleaseSoon, Channel::Telegram);
}

#[test]
fn test_product_released_alert_reaches_telegram() {
    delivered(AlertKind::ProductReleased, Channel::Telegram);
}

#[test]
fn test_summary_alert_reaches_telegram() {
    delivered(AlertKind::Summary, Channel::Telegram);
}

#[test]
fn test_site_warning_alert_reaches_telegram() {
    delivered(AlertKind::SiteWarning, Channel::Telegram);
}

#[test]
fn test_test_alert_reaches_telegram() {
    delivered(AlertKind::Test, Channel::Telegram);
}
