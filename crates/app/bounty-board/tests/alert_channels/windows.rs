/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:56:28.679220
+ Revised: 	2026/12/21 20:56:28.679220
*/

//! Every alert kind as a Windows toast: one toast with the alert's headline, opening its link.

use super::{Channel, delivered};
use bounty_board_alerts::AlertKind;

#[test]
fn test_new_event_alert_reaches_windows() {
    delivered(AlertKind::NewEvent, Channel::Windows);
}

#[test]
fn test_event_changed_alert_reaches_windows() {
    delivered(AlertKind::EventChanged, Channel::Windows);
}

#[test]
fn test_event_removed_alert_reaches_windows() {
    delivered(AlertKind::EventRemoved, Channel::Windows);
}

#[test]
fn test_new_regional_alert_reaches_windows() {
    delivered(AlertKind::NewRegional, Channel::Windows);
}

#[test]
fn test_regional_changed_alert_reaches_windows() {
    delivered(AlertKind::RegionalChanged, Channel::Windows);
}

#[test]
fn test_regional_removed_alert_reaches_windows() {
    delivered(AlertKind::RegionalRemoved, Channel::Windows);
}

#[test]
fn test_reminder_alert_reaches_windows() {
    delivered(AlertKind::Reminder, Channel::Windows);
}

#[test]
fn test_registration_opening_alert_reaches_windows() {
    delivered(AlertKind::RegistrationOpening, Channel::Windows);
}

#[test]
fn test_new_store_event_alert_reaches_windows() {
    delivered(AlertKind::NewStoreEvent, Channel::Windows);
}

#[test]
fn test_store_event_changed_alert_reaches_windows() {
    delivered(AlertKind::StoreEventChanged, Channel::Windows);
}

#[test]
fn test_store_event_cancelled_alert_reaches_windows() {
    delivered(AlertKind::StoreEventCancelled, Channel::Windows);
}

#[test]
fn test_store_event_removed_alert_reaches_windows() {
    delivered(AlertKind::StoreEventRemoved, Channel::Windows);
}

#[test]
fn test_store_reminder_alert_reaches_windows() {
    delivered(AlertKind::StoreReminder, Channel::Windows);
}

#[test]
fn test_store_registration_opening_alert_reaches_windows() {
    delivered(AlertKind::StoreRegistrationOpening, Channel::Windows);
}

#[test]
fn test_auto_entry_alert_reaches_windows() {
    delivered(AlertKind::AutoEntry, Channel::Windows);
}

#[test]
fn test_new_product_alert_reaches_windows() {
    delivered(AlertKind::NewProduct, Channel::Windows);
}

#[test]
fn test_product_changed_alert_reaches_windows() {
    delivered(AlertKind::ProductChanged, Channel::Windows);
}

#[test]
fn test_product_release_soon_alert_reaches_windows() {
    delivered(AlertKind::ProductReleaseSoon, Channel::Windows);
}

#[test]
fn test_product_released_alert_reaches_windows() {
    delivered(AlertKind::ProductReleased, Channel::Windows);
}

#[test]
fn test_summary_alert_reaches_windows() {
    delivered(AlertKind::Summary, Channel::Windows);
}

#[test]
fn test_site_warning_alert_reaches_windows() {
    delivered(AlertKind::SiteWarning, Channel::Windows);
}

#[test]
fn test_test_alert_reaches_windows() {
    delivered(AlertKind::Test, Channel::Windows);
}
