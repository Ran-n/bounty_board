/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:56:27.494732
+ Revised: 	2026/12/21 20:56:27.494732
*/

//! Every alert kind by e-mail: one letter to the address in settings with the alert's details and link, and how to read
//! its body as lettre encodes it.

use super::{Channel, delivered};
use bounty_board_alerts::AlertKind;

/// The letter's header and its body, decoded from the transfer encoding lettre picked for it.
pub fn read(letter: &[u8]) -> (String, String) {
    let text = String::from_utf8_lossy(letter).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").expect("a header and a body");
    let encoding = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Transfer-Encoding: "))
        .unwrap_or("7bit");
    let decoded = match encoding.trim() {
        "base64" => base64(body),
        "quoted-printable" => quoted_printable(body),
        _ => body.as_bytes().to_vec(),
    };
    let body = String::from_utf8(decoded)
        .expect("UTF-8 text")
        .replace("\r\n", "\n");
    (head.to_owned(), body)
}

fn base64(body: &str) -> Vec<u8> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digits: Vec<u32> = body
        .bytes()
        .filter_map(|b| LETTERS.iter().position(|l| *l == b))
        .map(|d| u32::try_from(d).expect("a base64 digit"))
        .collect();
    let mut bytes = Vec::new();
    for chunk in digits.chunks(4) {
        let mut word = 0;
        for (index, digit) in chunk.iter().enumerate() {
            word |= digit << (18 - 6 * index);
        }
        let word = word.to_be_bytes();
        bytes.extend_from_slice(&word[1..chunk.len()]);
    }
    bytes
}

fn quoted_printable(body: &str) -> Vec<u8> {
    let joined = body.replace("=\r\n", "");
    let (mut bytes, raw) = (Vec::new(), joined.as_bytes());
    let mut index = 0;
    while index < raw.len() {
        let hex = raw
            .get(index + 1..index + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (raw[index], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'=', Some(byte)) => {
                bytes.push(byte);
                index += 3;
            }
            (byte, _) => {
                bytes.push(byte);
                index += 1;
            }
        }
    }
    bytes
}

#[test]
fn test_new_event_alert_reaches_email() {
    delivered(AlertKind::NewEvent, Channel::Email);
}

#[test]
fn test_event_changed_alert_reaches_email() {
    delivered(AlertKind::EventChanged, Channel::Email);
}

#[test]
fn test_event_removed_alert_reaches_email() {
    delivered(AlertKind::EventRemoved, Channel::Email);
}

#[test]
fn test_new_regional_alert_reaches_email() {
    delivered(AlertKind::NewRegional, Channel::Email);
}

#[test]
fn test_regional_changed_alert_reaches_email() {
    delivered(AlertKind::RegionalChanged, Channel::Email);
}

#[test]
fn test_regional_removed_alert_reaches_email() {
    delivered(AlertKind::RegionalRemoved, Channel::Email);
}

#[test]
fn test_reminder_alert_reaches_email() {
    delivered(AlertKind::Reminder, Channel::Email);
}

#[test]
fn test_registration_opening_alert_reaches_email() {
    delivered(AlertKind::RegistrationOpening, Channel::Email);
}

#[test]
fn test_new_store_event_alert_reaches_email() {
    delivered(AlertKind::NewStoreEvent, Channel::Email);
}

#[test]
fn test_store_event_changed_alert_reaches_email() {
    delivered(AlertKind::StoreEventChanged, Channel::Email);
}

#[test]
fn test_store_event_cancelled_alert_reaches_email() {
    delivered(AlertKind::StoreEventCancelled, Channel::Email);
}

#[test]
fn test_store_event_removed_alert_reaches_email() {
    delivered(AlertKind::StoreEventRemoved, Channel::Email);
}

#[test]
fn test_store_reminder_alert_reaches_email() {
    delivered(AlertKind::StoreReminder, Channel::Email);
}

#[test]
fn test_store_registration_opening_alert_reaches_email() {
    delivered(AlertKind::StoreRegistrationOpening, Channel::Email);
}

#[test]
fn test_auto_entry_alert_reaches_email() {
    delivered(AlertKind::AutoEntry, Channel::Email);
}

#[test]
fn test_new_product_alert_reaches_email() {
    delivered(AlertKind::NewProduct, Channel::Email);
}

#[test]
fn test_product_changed_alert_reaches_email() {
    delivered(AlertKind::ProductChanged, Channel::Email);
}

#[test]
fn test_product_release_soon_alert_reaches_email() {
    delivered(AlertKind::ProductReleaseSoon, Channel::Email);
}

#[test]
fn test_product_released_alert_reaches_email() {
    delivered(AlertKind::ProductReleased, Channel::Email);
}

#[test]
fn test_summary_alert_reaches_email() {
    delivered(AlertKind::Summary, Channel::Email);
}

#[test]
fn test_site_warning_alert_reaches_email() {
    delivered(AlertKind::SiteWarning, Channel::Email);
}

#[test]
fn test_test_alert_reaches_email() {
    delivered(AlertKind::Test, Channel::Email);
}
