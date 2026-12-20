/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.796627
+ Revised: 	2026/12/20 01:11:44.307592
*/

//! `test_notifiers.py`'s Telegram photo cases: a picture as a photo with the text as its caption, uploaded from a
//! photo source, and the text alone when the picture can't be had or sent.

use super::json;
use super::telegram::{ok, telegram};
use super::telegram_settings;
use crate::photos::PhotoSource;
use bounty_board_alerts::{Message, Notifier, NotifyError};
use bounty_board_core::log_capture::logs_at;
use bounty_board_http::testing::Server;
use serde_json::json as value;
use std::sync::Arc;

const PICTURE: &str = "https://x.test/op18.webp";

fn photo_msg() -> Message {
    Message {
        title: "Bounty Board: NEW PRODUCT".to_owned(),
        headlines: vec!["NEW PRODUCT".to_owned()],
        body: "short body".to_owned(),
        link: "https://x.test/p".to_owned(),
        image: PICTURE.to_owned(),
    }
}

/// JPEG bytes, or a failure, for every picture.
struct Photos {
    fail: bool,
}

impl PhotoSource for Photos {
    fn jpeg(&self, url: &str) -> Result<Vec<u8>, NotifyError> {
        if self.fail {
            return Err(NotifyError(format!("picture {url}: unavailable")));
        }
        Ok(b"JPEG BYTES".to_vec())
    }
}

#[test]
fn test_telegram_sends_a_picture_as_a_photo_with_the_text_as_caption() {
    let server = Server::start(|_| ok());
    telegram(&server)
        .send(&photo_msg(), &telegram_settings())
        .unwrap();
    let sent = server.calls("sendPhoto")[0].json();
    assert_eq!(
        (sent["photo"].as_str(), sent["chat_id"].as_str()),
        (Some(PICTURE), Some("42"))
    );
    assert_eq!(
        sent["caption"],
        "Bounty Board: NEW PRODUCT\n\nshort body\n\nhttps://x.test/p"
    );
    assert!(server.calls("sendMessage").is_empty());
}

#[test]
fn test_telegram_sends_the_text_alone_when_the_picture_fails() {
    let server = Server::start(|seen| {
        if seen.target.ends_with("sendPhoto") {
            json(
                400,
                &value!({"ok": false, "description": "Bad Request: failed to get HTTP URL content"}),
            )
        } else {
            ok()
        }
    });
    let (sent, logged) = logs_at(tracing::Level::WARN, || {
        telegram(&server).send(&photo_msg(), &telegram_settings())
    });
    sent.unwrap();
    assert!(
        server.calls("sendMessage")[0].json()["text"]
            .as_str()
            .unwrap()
            .contains("short body")
    );
    assert!(
        logged.contains("failed to get HTTP URL content"),
        "{logged}"
    );
}

#[test]
fn test_telegram_text_too_long_for_a_caption_follows_the_photo() {
    let server = Server::start(|_| ok());
    let message = Message {
        body: "x".repeat(2000),
        link: String::new(),
        headlines: Vec::new(),
        ..photo_msg()
    };
    telegram(&server)
        .send(&message, &telegram_settings())
        .unwrap();
    assert_eq!(
        server.calls("sendPhoto")[0].json()["caption"],
        "Bounty Board: NEW PRODUCT"
    );
    let text = server.calls("sendMessage")[0].json()["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.contains(&"x".repeat(2000)));
}

#[test]
fn test_telegram_uploads_the_picture_when_it_has_a_photo_source() {
    let server = Server::start(|_| ok());
    let notifier = telegram(&server).with_photos(Arc::new(Photos { fail: false }));
    notifier.send(&photo_msg(), &telegram_settings()).unwrap();
    let request = &server.calls("sendPhoto")[0];
    assert!(
        request
            .header("content-type")
            .unwrap()
            .starts_with("multipart/form-data")
    );
    let body = request.text();
    assert!(
        body.contains("JPEG BYTES")
            && body.contains(r#"filename="picture.jpg""#)
            && body.contains("short body")
    );
    assert!(!body.split("short body").next().unwrap().contains(PICTURE)); // sent as a file, not an address
    assert!(
        body.contains(r#"name="chat_id""#) && body.contains("\r\n\r\n42\r\n"),
        "{body}"
    );
}

#[test]
fn test_telegram_sends_the_text_alone_when_the_picture_cant_be_had() {
    let server = Server::start(|_| ok());
    let notifier = telegram(&server).with_photos(Arc::new(Photos { fail: true }));
    notifier.send(&photo_msg(), &telegram_settings()).unwrap();
    assert!(server.calls("sendPhoto").is_empty());
    assert!(
        server.calls("sendMessage")[0].json()["text"]
            .as_str()
            .unwrap()
            .contains("short body")
    );
}

#[test]
fn unit_an_upload_telegram_refuses_leaves_the_text_alone() {
    let server = Server::start(|seen| {
        if seen.target.ends_with("sendPhoto") {
            json(
                400,
                &value!({"ok": false, "description": "Bad Request: PHOTO_INVALID_DIMENSIONS"}),
            )
        } else {
            ok()
        }
    });
    let notifier = telegram(&server).with_photos(Arc::new(Photos { fail: false }));
    notifier.send(&photo_msg(), &telegram_settings()).unwrap();
    assert_eq!(server.calls("sendPhoto").len(), 1);
    assert!(
        server.calls("sendMessage")[0].json()["text"]
            .as_str()
            .unwrap()
            .contains("short body")
    );
}

#[test]
fn unit_a_caption_holding_the_boundary_gets_another_one() {
    let server = Server::start(|_| ok());
    let notifier = telegram(&server).with_photos(Arc::new(Photos { fail: false }));
    let message = Message {
        body: "--bounty-board-photo-0 is no boundary here".to_owned(),
        ..photo_msg()
    };
    notifier.send(&message, &telegram_settings()).unwrap();
    let request = &server.calls("sendPhoto")[0];
    let boundary = request.header("content-type").unwrap();
    let boundary = boundary.split("boundary=").nth(1).unwrap().to_owned();
    assert_eq!(boundary, "bounty-board-photo-1");
    assert!(request.text().ends_with(&format!("\r\n--{boundary}--\r\n")));
}
