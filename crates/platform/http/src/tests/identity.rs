/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.931316
+ Revised: 	2026/12/20 01:11:36.749961
*/

//! How the app introduces itself (the Python app's `tests/adapters/test_http_identity.py`).

use super::client;
use crate::testing::{Reply, Server};
use crate::{GEOCODER_USER_AGENT, LICENCE_USER_AGENT, Request, USER_AGENT, VERSION};

#[test]
fn test_the_user_agents_carry_the_running_version() {
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    assert!(GEOCODER_USER_AGENT.starts_with(&format!("bounty_board/{VERSION} ")));
    assert_eq!(LICENCE_USER_AGENT, format!("bounty_board/{VERSION}"));
}

#[test]
fn unit_every_request_carries_the_app_s_user_agent_unless_it_names_one() {
    let server = Server::scripted(vec![Reply::status(200), Reply::status(200)]);
    let (client, _) = client();
    client.send(&Request::get(server.url("/a"))).unwrap();
    let named = Request::get(server.url("/b")).header("user-agent", LICENCE_USER_AGENT);
    client.send(&named).unwrap();
    let heads: Vec<String> = server
        .requests()
        .into_iter()
        .map(|seen| seen.head.to_ascii_lowercase())
        .collect();
    assert!(
        heads[0].contains(&format!("user-agent: {}", USER_AGENT.to_ascii_lowercase())),
        "{}",
        heads[0]
    );
    assert!(
        heads[1].contains(&format!("user-agent: {LICENCE_USER_AGENT}")),
        "{}",
        heads[1]
    );
    assert_eq!(heads[1].matches("user-agent").count(), 1, "{}", heads[1]);
}
