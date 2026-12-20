/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:17:40.534342
+ Revised: 	2026/12/20 01:11:39.293158
*/

//! What `{:?}` shows of requests, answers and routes: never a query, a header's value, a body or a password,
//! since panics and log lines may print them.

use super::client;
use crate::testing::{Reply, Server};
use crate::{Method, Request, Route};

#[test]
fn unit_debug_output_never_shows_a_secret() {
    let server = Server::scripted(vec![Reply::new(200, "ok"), Reply::new(200, "ok")]);
    let (client, _) = client();
    let request = Request::new(Method::Post, server.url("/api?token=secret"))
        .header("x-authentication", "secret-token")
        .body("application/json", "{\"password\":\"secret\"}");
    let request_shown = format!("{request:?}");
    assert!(request_shown.contains("x-authentication") && request_shown.contains("Post"));
    let answer = client
        .send(&Request::get(server.url("/a?token=secret")))
        .unwrap();
    let stream = client
        .open(&Request::get(server.url("/b?token=secret")))
        .unwrap();
    let route = Route::Proxy("socks5h://user:secret@127.0.0.1:1080".into());
    let shown = [
        request_shown,
        format!("{answer:?}"),
        format!("{stream:?}"),
        format!("{route:?}"),
    ];
    for text in &shown {
        assert!(!text.contains("secret"), "{text}");
    }
    assert!(shown[3].contains("127.0.0.1:1080"), "{}", shown[3]);
    assert_eq!(
        format!("{:?} {:?}", Route::Direct, Route::Environment),
        "Direct Environment"
    );
}
