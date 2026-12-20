/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.258650
+ Revised: 	2026/12/20 13:05:18.830592
*/

//! A picture read for the window, which keeps nothing.

use super::files::{URL, host, png};
use crate::reader::HttpPictureReader;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::pictures::PictureReader;
use bounty_board_http::USER_AGENT;
use bounty_board_http::testing::Reply;

#[test]
fn unit_a_picture_is_read_from_its_address() {
    let server = host(|| Reply::ok(png()));
    let reader = HttpPictureReader::new(server.proxied());
    assert_eq!(reader.read(URL).ok(), Some(png()));
    assert_eq!(server.requests()[0].header("user-agent"), Some(USER_AGENT));
}

#[test]
fn unit_what_is_no_picture_is_refused_and_logged_without_its_query() {
    let server = host(|| Reply::ok(b"<html>are you a robot?</html>"));
    let reader = HttpPictureReader::new(server.proxied());
    let (read, log) = logs_at(tracing::Level::WARN, || reader.read(URL));
    let error = read.expect_err("not a picture").to_string();
    for told in [&error, &log] {
        assert!(told.contains("not a readable picture"), "{told}");
        assert!(told.contains("Playmat.WEBP?…") && !told.contains("v=2"));
    }
}
