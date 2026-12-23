/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.432457
+ Revised: 	2026/12/21 15:35:50.031022
*/

//! GitLab's feed: its permalink redirected to the numbered release, its assets' links read, and the two forges
//! asked together (the in-app updater standard's GitLab source).

use super::{
    client, client_pausing,
    github::{answer, files},
    server::Server,
};
use crate::{
    answer::Answer,
    forge::{
        ForgeFeed, GITLAB_RELEASES_ENV, GITLAB_URL, address, chosen_address, parse_gitlab, upcoming,
    },
    forges,
};
use bounty_board_core::{SourceError, log_capture::logs_at};
use bounty_board_http::testing::Reply;
use bounty_board_update::{Forges, ReleaseFeed, Version};
use serde_json::{Value, json};
use std::ffi::OsString;
use tracing::Level;

const PERMALINK: &str = "/api/v4/projects/me%2Fapp/releases/permalink/latest";
const NUMBERED: &str = "/api/v4/projects/me%2Fapp/releases/v0.17.0";
const DOWNLOAD: &str = "https://gitlab.com/Ran-n/bounty_board/-/releases/v0.17.0/downloads/";

/// The fields of a real `/releases/permalink/latest` answer the app reads.
fn gitlab_answer(tag: &str, assets: &[String]) -> Value {
    json!({
        "tag_name": tag,
        "name": tag,
        "_links": {"self": format!("https://gitlab.com/Ran-n/bounty_board/-/releases/{tag}")},
        "assets": {"count": assets.len(), "links": assets.iter().map(|name| json!({
            "name": name,
            "url": format!("https://gitlab.com/uploads/{name}"),
            "direct_asset_url": format!("{DOWNLOAD}{name}"),
        })).collect::<Vec<_>>()},
    })
}

#[test]
fn test_gitlab_follows_its_permalink_to_the_latest_release() {
    let server = Server::start();
    server.route(
        PERMALINK,
        vec![Reply::status(303).header("location", NUMBERED)],
    );
    server.route(
        NUMBERED,
        vec![Reply::ok(gitlab_answer("v0.17.0", &files()).to_string())],
    );
    let feed = ForgeFeed::gitlab(client(), server.url(PERMALINK));
    let release = feed.latest().unwrap();
    assert_eq!(release.version, Version::new(0, 17, 0));
    assert_eq!(
        release.page_url,
        "https://gitlab.com/Ran-n/bounty_board/-/releases/v0.17.0"
    );
    let [_, _, build] = files();
    assert_eq!(release.binary_url, Some(format!("{DOWNLOAD}{build}")));
    assert!(release.installable() && feed.name() == "GitLab");
    let head = server.requests().remove(0).head;
    assert!(
        head.to_ascii_lowercase()
            .contains("accept: application/json\r\n"),
        "{head}"
    );
}

#[test]
fn test_gitlab_takes_the_plain_url_when_a_link_has_no_direct_one() {
    let value = json!({"tag_name": "1.0.0", "_links": {"self": "p"}, "assets": {"links": [
        {"name": "a", "url": "https://x/a"},
        "not an asset",
    ]}});
    let parsed = parse_gitlab(&value).unwrap();
    assert_eq!(parsed.assets, [("a".to_owned(), "https://x/a".to_owned())]);
}

#[test]
fn test_gitlab_answers_missing_a_field_are_layout_errors() {
    let cases = [
        (
            json!({"tag_name": "v1.0.0", "assets": {"links": []}}),
            "KeyError: '_links'",
        ),
        (
            json!({"tag_name": "v1.0.0", "_links": {"self": "p"}}),
            "KeyError: 'assets'",
        ),
        (
            json!({"_links": {"self": "p"}, "assets": {"links": []}}),
            "KeyError: 'tag_name'",
        ),
        (
            json!({"tag_name": "v1.0.0", "_links": {"self": "p"}, "assets": {"links": [{"name": "a"}]}}),
            "KeyError: 'direct_asset_url'",
        ),
        (
            json!({"tag_name": "v1.0.0", "_links": {"self": "p"}, "assets": {"links": 5}}),
            "TypeError: 'int' object is not iterable",
        ),
        (
            json!({"tag_name": "v1.0.0", "_links": "p", "assets": {"links": []}}),
            "TypeError: string indices must be integers, not 'str'",
        ),
    ];
    for (value, why) in cases {
        assert_eq!(
            parse_gitlab(&value),
            Err::<Answer, _>(why.to_owned()),
            "{value}"
        );
    }
}

#[test]
fn test_both_forges_are_asked_and_the_newest_wins() {
    let server = Server::start();
    server.route(
        "/github",
        vec![Reply::ok(answer("v0.17.0", &files()).to_string())],
    );
    server.route(
        "/gitlab",
        vec![Reply::ok(gitlab_answer("v0.18.0", &[]).to_string())],
    );
    let both = Forges::new(vec![
        Box::new(ForgeFeed::github(client(), server.url("/github"))),
        Box::new(ForgeFeed::gitlab(client(), server.url("/gitlab"))),
    ]);
    assert_eq!(both.latest().unwrap().version, Version::new(0, 18, 0));
    assert_eq!((server.count("/github"), server.count("/gitlab")), (1, 1));
}

#[test]
fn test_both_forges_down_report_both_reasons() {
    let server = Server::start();
    server.route("/github", vec![Reply::status(429)]);
    server.route("/gitlab", vec![Reply::ok("<html>")]);
    let (client, _) = client_pausing();
    let both = Forges::new(vec![
        Box::new(ForgeFeed::github(client.clone(), server.url("/github"))),
        Box::new(ForgeFeed::gitlab(client, server.url("/gitlab"))),
    ]);
    let error = both.latest().unwrap_err();
    assert!(matches!(error, SourceError::Unreachable(_)), "{error:?}");
    let text = error.to_string();
    assert!(
        text.starts_with("GitHub: ") && text.contains("HTTP 429") && text.contains("; GitLab: "),
        "{text}"
    );
}

/// [`gitlab_answer`] as GitLab marks a release dated in the future, the release workflow's draft.
fn upcoming_answer(tag: &str) -> Value {
    let mut value = gitlab_answer(tag, &files());
    value["upcoming_release"] = json!(true);
    value["released_at"] = json!("2099-12-31T00:00:00.000Z");
    value
}

#[test]
fn regression_an_upcoming_gitlab_release_is_not_offered() {
    // The release job dates its release 2099 until the maintainer publishes it, and the permalink picks by that
    // date: every copy would have installed a release not yet published.
    let server = Server::start();
    server.route(
        "/gitlab",
        vec![Reply::ok(upcoming_answer("v0.18.0").to_string())],
    );
    let feed = ForgeFeed::gitlab(client(), server.url("/gitlab"));
    let (error, logs) = logs_at(Level::DEBUG, || feed.latest().unwrap_err());
    assert!(matches!(error, SourceError::Missing(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .ends_with("/gitlab: the latest release, 0.18.0, is upcoming: not published yet"),
        "{error}"
    );
    assert!(!logs.contains("latest release 0.18.0 (build"), "{logs}");
}

#[test]
fn regression_with_gitlab_upcoming_the_published_release_on_github_is_the_one_found() {
    let server = Server::start();
    server.route(
        "/github",
        vec![Reply::ok(answer("v0.17.0", &files()).to_string())],
    );
    server.route(
        "/gitlab",
        vec![Reply::ok(upcoming_answer("v0.18.0").to_string())],
    );
    let both = Forges::new(vec![
        Box::new(ForgeFeed::github(client(), server.url("/github"))),
        Box::new(ForgeFeed::gitlab(client(), server.url("/gitlab"))),
    ]);
    assert_eq!(both.latest().unwrap().version, Version::new(0, 17, 0));
}

#[test]
fn unit_only_a_release_gitlab_marks_upcoming_is_upcoming() {
    assert!(upcoming(&upcoming_answer("v1.0.0")));
    let published = gitlab_answer("v1.0.0", &[]);
    assert!(!upcoming(&published), "no field: published");
    for marked in [json!(false), json!("true"), json!(1), Value::Null] {
        let mut value = published.clone();
        value["upcoming_release"] = marked.clone();
        assert!(!upcoming(&value), "{marked}");
    }
    let mut value = published;
    value["upcoming_release"] = json!(false);
    let feed_value = value.to_string();
    let server = Server::start();
    server.route("/gitlab", vec![Reply::ok(feed_value)]);
    let feed = ForgeFeed::gitlab(client(), server.url("/gitlab"));
    assert_eq!(feed.latest().unwrap().version, Version::new(1, 0, 0));
}

#[test]
fn test_the_forges_are_this_repos_unless_the_environment_names_others() {
    assert_eq!(
        GITLAB_URL,
        "https://gitlab.com/api/v4/projects/Ran-n%2Fbounty_board/releases/permalink/latest"
    );
    assert_eq!(GITLAB_RELEASES_ENV, "BOUNTY_BOARD_GITLAB_RELEASES_URL");
    assert_eq!(
        address("BOUNTY_BOARD_TEST_NO_SUCH_VARIABLE", GITLAB_URL),
        GITLAB_URL
    );
    let path = std::env::var("PATH").unwrap();
    assert_eq!(address("PATH", GITLAB_URL), path);
    assert_eq!(forges(&client()).name(), "releases");
}

#[test]
fn regression_an_empty_or_unreadable_variable_names_the_default_forge() {
    let chosen = |value: Option<OsString>| chosen_address(GITLAB_RELEASES_ENV, value, GITLAB_URL);
    assert_eq!(chosen(None), GITLAB_URL);
    assert_eq!(
        chosen(Some(OsString::new())),
        GITLAB_URL,
        "empty: Python's `or`"
    );
    assert_eq!(
        chosen(Some("http://127.0.0.1:9/x".into())),
        "http://127.0.0.1:9/x"
    );
    let (address, logs) = logs_at(Level::WARN, || chosen(Some(not_unicode())));
    assert_eq!(address, GITLAB_URL);
    assert!(
        logs.contains("WARN")
            && logs.contains("bounty_board::releases")
            && logs.contains("BOUNTY_BOARD_GITLAB_RELEASES_URL is not Unicode"),
        "{logs}"
    );
}

/// A value Windows can hold in a variable and Rust can't read as text: a lone surrogate.
#[cfg(windows)]
fn not_unicode() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&[0x68, 0xD800, 0x69])
}

#[cfg(unix)]
fn not_unicode() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(vec![0x68, 0xFF, 0x69])
}
