/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.371309
+ Revised: 	2026/12/23 07:59:07.671962
*/

//! GitHub's feed: the latest release read from its API, this system's build, checksum and signature picked by
//! name, and every way the read can fail turned into a `SourceError` with a readable text
//! (`tests/adapters/test_github_releases.py`).

use super::{client, client_pausing, server::Server};
use crate::forge::{ForgeFeed, GITHUB_URL, RELEASES_ENV, user_agent};
use bounty_board_core::{SourceError, log_capture::logs_at};
use bounty_board_http::testing::{Reply, refused_url};
use bounty_board_update::{ReleaseFeed, Version, names};
use serde_json::{Value, json};
use tracing::Level;

const PATH: &str = "/repos/me/app/releases/latest";
const DOWNLOAD: &str = "https://github.com/Ran-n/bounty_board/releases/download/v0.17.0/";

/// This system's build, its checksum and its signature, for 0.17.0.
pub(super) fn files() -> [String; 3] {
    let build = names::asset_name("0.17.0", names::TARGET);
    [
        names::checksum_name(&build),
        names::signature_name(&build),
        build,
    ]
    .map(|name| name.clone())
}

/// The fields of a real `/releases/latest` answer the app reads, plus some it doesn't.
pub(super) fn answer(tag: &str, assets: &[String]) -> Value {
    let mut names: Vec<String> = assets.to_vec();
    names.push("bounty_board-0.17.0-py3-none-any.whl".to_owned());
    json!({
        "tag_name": tag,
        "name": tag,
        "draft": false,
        "prerelease": false,
        "html_url": format!("https://github.com/Ran-n/bounty_board/releases/tag/{tag}"),
        "assets": names.iter().map(|name| json!({
            "name": name,
            "browser_download_url": format!("{DOWNLOAD}{name}"),
            "size": 98,
            "content_type": "application/octet-stream",
        })).collect::<Vec<_>>(),
    })
}

fn serving(body: &Value) -> (Server, ForgeFeed) {
    let server = Server::start();
    server.route(PATH, vec![Reply::ok(body.to_string())]);
    let feed = ForgeFeed::github(client(), server.url(PATH));
    (server, feed)
}

#[test]
fn test_a_real_shaped_answer_gives_the_version_page_and_both_files() {
    let [checksum, signature, build] = files();
    let (_server, feed) = serving(&answer("v0.17.0", &files()));
    let release = feed.latest().unwrap();
    assert_eq!(release.version, Version::new(0, 17, 0));
    assert_eq!(
        release.page_url,
        "https://github.com/Ran-n/bounty_board/releases/tag/v0.17.0"
    );
    assert_eq!(release.binary_url, Some(format!("{DOWNLOAD}{build}")));
    assert_eq!(release.checksum_url, Some(format!("{DOWNLOAD}{checksum}")));
    assert_eq!(
        release.signature_url,
        Some(format!("{DOWNLOAD}{signature}"))
    );
    assert!(release.installable());
}

#[test]
fn test_a_release_without_the_windows_zip_has_no_files() {
    let (_server, feed) = serving(&answer("v0.17.0", &[]));
    let release = feed.latest().unwrap();
    assert!(
        release.binary_url.is_none()
            && release.checksum_url.is_none()
            && release.signature_url.is_none()
    );
    assert!(!release.installable());
}

#[test]
fn test_a_release_without_its_signature_is_listed_but_not_installable() {
    // A release nobody signed is never offered: the feed lists it, the checker says it has no build yet.
    let [checksum, _, build] = files();
    let (_server, feed) = serving(&answer("v0.17.0", &[checksum, build]));
    let release = feed.latest().unwrap();
    assert!(
        release.signature_url.is_none() && release.binary_url.is_some() && !release.installable()
    );
}

#[test]
fn test_the_signature_is_the_zips_own_and_only_its_version_is_taken() {
    let other = names::signature_name(&names::asset_name("0.16.1", names::TARGET));
    let (_server, feed) = serving(&answer("v0.17.0", &[other]));
    let release = feed.latest().unwrap();
    assert!(release.binary_url.is_none() && release.signature_url.is_none());
}

#[test]
fn test_assets_of_another_version_are_not_taken() {
    let other = names::asset_name("0.16.1", names::TARGET);
    let (_server, feed) = serving(&answer("v0.17.0", &[other]));
    assert!(feed.latest().unwrap().binary_url.is_none());
}

#[test]
fn test_the_signature_asset_is_named_after_the_zip() {
    let build = names::asset_name("0.17.0", names::TARGET);
    assert_eq!(
        names::signature_name(&build),
        "bounty-board-0.17.0-windows-x86_64-portable.exe.minisig"
    );
    // The 0.x copies' zip keeps its own `.sig` beside it, which this app never reads.
    let zip = names::bridge_zip_name("0.17.0");
    assert_eq!(
        names::bridge_signature_name(&zip),
        "bounty-board-0.17.0-windows.zip.sig"
    );
}

#[test]
fn test_the_user_agent_and_accept_headers_are_sent() {
    let (server, feed) = serving(&answer("v0.17.0", &files()));
    feed.latest().unwrap();
    let head = server.requests().pop().unwrap().head;
    let head = head.to_ascii_lowercase();
    assert!(
        head.contains(&format!("user-agent: {}\r\n", user_agent())),
        "{head}"
    );
    assert!(
        head.contains("accept: application/vnd.github+json\r\n"),
        "{head}"
    );
    assert_eq!(
        user_agent(),
        format!("bounty_board/{}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn test_an_http_error_is_a_feed_error_naming_the_status() {
    for (status, words) in [
        (404, "HTTP 404 Not Found"),
        (403, "HTTP 403 Forbidden"),
        (500, "HTTP 500 Internal Server Error"),
    ] {
        let server = Server::start();
        server.route(
            PATH,
            vec![Reply::status(status).body(r#"{"message": "API rate limit exceeded"}"#)],
        );
        let error = ForgeFeed::github(client(), server.url(PATH))
            .latest()
            .unwrap_err();
        assert!(
            matches!(error, SourceError::Unreachable(_)),
            "{status}: not a layout error: {error:?}"
        );
        assert_eq!(error.to_string(), format!("{}: {words}", server.url(PATH)));
    }
}

#[test]
fn test_a_429_is_tried_again_then_reported() {
    let server = Server::start();
    server.route(PATH, vec![Reply::status(429).header("retry-after", "2")]);
    let (client, pauses) = client_pausing();
    let error = ForgeFeed::github(client, server.url(PATH))
        .latest()
        .unwrap_err();
    assert!(error.to_string().contains("HTTP 429"), "{error}");
    assert_eq!(server.count(PATH), 3);
    assert_eq!(*pauses.lock().unwrap(), [2.0, 2.0]);
}

#[test]
fn test_a_503_then_200_succeeds() {
    let server = Server::start();
    server.route(
        PATH,
        vec![
            Reply::status(503),
            Reply::ok(answer("v0.17.0", &files()).to_string()),
        ],
    );
    let (client, pauses) = client_pausing();
    assert_eq!(
        ForgeFeed::github(client, server.url(PATH))
            .latest()
            .unwrap()
            .version,
        Version::new(0, 17, 0)
    );
    assert_eq!(pauses.lock().unwrap().len(), 1);
}

#[test]
fn test_being_offline_is_a_feed_error() {
    let url = refused_url(PATH);
    let (client, _) = client_pausing();
    let error = ForgeFeed::github(client, &url).latest().unwrap_err();
    let SourceError::Unreachable(text) = &error else {
        panic!("{error:?}");
    };
    // The cause is named after the address, as Python's "ConnectError: getaddrinfo failed".
    let cause = text
        .strip_prefix(&format!("{url}: "))
        .unwrap_or_else(|| panic!("{text}"));
    assert_eq!(cause, "Io: connection refused", "{text}");
}

#[test]
fn test_an_answer_the_app_doesnt_understand_is_a_layout_error() {
    for body in [
        "<html>not json</html>",
        r#"{"html_url": "x"}"#,
        r#"{"tag_name": "v1.2", "html_url": "x"}"#,
        "[]",
        "null",
    ] {
        let server = Server::start();
        server.route(PATH, vec![Reply::ok(body)]);
        let error = ForgeFeed::github(client(), server.url(PATH))
            .latest()
            .unwrap_err();
        assert!(matches!(error, SourceError::Layout(_)), "{body}: {error:?}");
        let text = error.to_string();
        assert!(
            text.starts_with(&server.url(PATH)) && text.contains("unexpected answer"),
            "{text}"
        );
    }
}

#[test]
fn regression_an_unexpected_answer_is_reported_in_pythons_words() {
    for (body, why) in [
        (
            r#""hello""#,
            "TypeError: string indices must be integers, not 'str'",
        ),
        (
            "<html>",
            "JSONDecodeError: Expecting value: line 1 column 1 (char 0)",
        ),
        ("{}", "KeyError: 'tag_name'"),
    ] {
        let server = Server::start();
        server.route(PATH, vec![Reply::ok(body)]);
        let url = server.url(PATH);
        let error = ForgeFeed::github(client(), &url).latest().unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{url}: unexpected answer ({why})")
        );
    }
}

#[test]
fn test_an_asset_without_a_name_is_a_layout_error() {
    let body = r#"{"tag_name": "v1.0.0", "html_url": "x", "assets": [{"size": 1}]}"#;
    let (_server, feed) = serving(&serde_json::from_str(body).unwrap());
    assert!(matches!(feed.latest(), Err(SourceError::Layout(_))));
}

#[test]
fn test_the_default_address_is_this_repos_latest_release() {
    assert_eq!(
        GITHUB_URL,
        "https://api.github.com/repos/Ran-n/bounty_board/releases/latest"
    );
    assert_eq!(RELEASES_ENV, "BOUNTY_BOARD_RELEASES_URL");
}

#[test]
fn test_a_query_in_the_address_stays_out_of_the_error() {
    let server = Server::start();
    server.route(PATH, vec![Reply::status(503)]); // tried again, so the retries log the address too
    let (client, _) = client_pausing();
    let feed = ForgeFeed::github(client, format!("{}?token=secret", server.url(PATH)));
    let (error, logs) = logs_at(Level::INFO, || feed.latest().unwrap_err());
    assert!(
        logs.contains("trying again") && !logs.contains("secret"),
        "{logs}"
    );
    assert!(!error.to_string().contains("secret"), "{error}");
}

/// An installed copy is offered the setup: its files, its own proof, and no build when the release has none.
#[test]
fn test_an_installed_copy_is_offered_the_setup_and_its_proof() {
    use bounty_board_update::names::Build;
    let setup = names::installer_name("0.17.0", names::TARGET);
    let mut assets = files().to_vec();
    assets.extend([
        names::checksum_name(&setup),
        names::signature_name(&setup),
        setup.clone(),
    ]);
    let (_server, feed) = serving(&answer("v0.17.0", &assets));
    let release = feed.with_build(Build::Setup).latest().unwrap();
    assert_eq!(release.build, Build::Setup);
    assert_eq!(release.binary_url, Some(format!("{DOWNLOAD}{setup}")));
    assert_eq!(release.checksum_url, Some(format!("{DOWNLOAD}{setup}.b3")));
    assert_eq!(
        release.signature_url,
        Some(format!("{DOWNLOAD}{setup}.minisig"))
    );
    let (_server, feed) = serving(&answer("v0.17.0", &files()));
    let portable_only = feed.with_build(Build::Setup).latest().unwrap();
    assert!(
        !portable_only.installable(),
        "no setup: announced, never offered"
    );
}
