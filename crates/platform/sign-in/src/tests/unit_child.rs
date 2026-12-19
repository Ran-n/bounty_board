/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.600816
+ Revised: 	2026/12/16 03:56:14.464294
*/

//! The real child process waited for and ended, and the small text helpers of the window.

use crate::child::look::html_escape;
use crate::child::worker::{log_calls, url_path};
use crate::process::{Spawner, SystemSpawner};
use crate::sign_in::{text_of, truthy};
use bounty_board_core::log_capture::logs_at;
use serde_json::{Value, json};
use std::time::Duration;
use tracing::Level;

#[test]
fn unit_a_real_child_is_waited_for_and_ended() {
    let program = super::real_windows::window_program();
    assert!(
        SystemSpawner
            .spawn(&[], tempfile::tempfile().unwrap())
            .is_err()
    );
    let command = [program, crate::child::READ_PAGE.to_owned()];
    // the reader waits for its settings: it runs until ended
    let mut child = SystemSpawner
        .spawn(&command, tempfile::tempfile().unwrap())
        .unwrap();
    let (input, output) = (child.take_input(), child.take_output());
    assert!(input.is_some() && output.is_some());
    assert_eq!(child.wait_for(Duration::from_millis(50)).unwrap(), None);
    child.kill().unwrap();
    assert!(child.wait_for(Duration::from_secs(5)).unwrap().is_some());
    // ending it again is no failure
    child.kill().unwrap();
    drop((input, output));
}

#[test]
fn unit_a_connection_closed_before_its_request_is_passed_over() {
    let site = crate::test_site::TestSite::start();
    let address = site
        .url("/")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    drop(std::net::TcpStream::connect(address).unwrap());
    // the site still answers the next one
    let client = bounty_board_http::Client::new(&bounty_board_http::Route::Direct).unwrap();
    assert!(
        client
            .send(&bounty_board_http::Request::get(site.url("/shop")))
            .is_ok()
    );
}

#[test]
fn unit_a_window_of_no_known_kind_ends_at_once() {
    let command = [super::real_windows::window_program(), "nope".to_owned()];
    let mut child = SystemSpawner
        .spawn(&command, tempfile::tempfile().unwrap())
        .unwrap();
    assert_eq!(child.wait_for(Duration::from_secs(30)).unwrap(), Some(2));
}

#[test]
fn unit_the_small_text_helpers_follow_python() {
    assert_eq!(
        html_escape(r#"<a href="x">'&'</a>"#),
        "&lt;a href=&quot;x&quot;&gt;&#x27;&amp;&#x27;&lt;/a&gt;"
    );
    assert_eq!(url_path("/api/user?x=1"), "/api/user");
    assert_eq!(url_path("a/b//c"), "a/b//c");
    let truth: Vec<bool> = [
        json!(null),
        json!(0),
        json!(2),
        json!(""),
        json!("a"),
        json!([]),
        json!([1]),
        json!({}),
        json!({"a": 1}),
        json!(true),
        json!(false),
    ]
    .iter()
    .map(truthy)
    .collect();
    assert_eq!(
        truth,
        [
            false, false, true, false, true, false, true, false, true, true, false
        ]
    );
    assert_eq!(text_of(&json!(5)), "5");
}

#[test]
fn unit_logged_calls_name_odd_values_as_python_does() {
    let recorded =
        json!([{"method": null, "url": "https://x/api/a", "status": true}, {"status": false}])
            .to_string();
    let (_, logged) = logs_at(Level::INFO, || log_calls(&Value::String(recorded)));
    assert!(
        logged.contains("TCG+ site called None /api/a: HTTP True"),
        "{logged}"
    );
    assert!(
        logged.contains("TCG+ site called None None: HTTP False"),
        "{logged}"
    );
}
