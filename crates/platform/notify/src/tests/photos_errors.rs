/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.501096
+ Revised: 	2026/12/20 01:11:44.049770
*/

//! `test_photos_errors.py`: the error that reaches the screen is translated and carries no address.

use super::photos::{SavedAt, URL, as_saved, folders, webp};
use crate::photos::{BAD_ADDRESS, PhotoSource, SavedPhotos, plain};
use bounty_board_alerts::NotifyError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::pictures::PictureFiles;
use bounty_board_http::testing::{Reply, Server, direct};
use bounty_board_i18n::t;
use std::sync::Arc;

const TARGET: &str = "bounty_board::notify::photos";

/// The lines `logged` has from the photos.
fn ours(logged: &str) -> Vec<&str> {
    logged
        .lines()
        .filter(|line| line.contains(TARGET))
        .collect()
}

#[test]
fn regression_the_error_shown_to_the_user_has_no_url_or_exception_text() {
    // NotifyError carried 'picture <url>: <exception>' and the Alerts tab showed it as it was.
    let server = Server::start(|_| Reply::new(404, Vec::new()));
    let dir = tempfile::tempdir().unwrap();
    let client = server.proxied();
    let photos = SavedPhotos::new(as_saved(&folders(dir.path(), &client)), client);
    let (got, logged) = logs_at(tracing::Level::WARN, || photos.jpeg(URL));
    let NotifyError(shown) = got.unwrap_err();
    assert_eq!(shown, t("notify.photo.unavailable"));
    assert!(
        !shown.contains("x.test") && !shown.contains("404"),
        "{shown}"
    );
    assert!(
        logged.contains("http://x.test/products/op18/img_item01.webp") && !logged.contains("_=abc"),
        "{logged}"
    );
    let lines: Vec<&str> = logged.lines().collect();
    assert!(
        lines.len() == 1 && lines[0].contains("WARN") && lines[0].contains(TARGET),
        "{logged}"
    );
}

#[test]
fn regression_an_unreadable_saved_copy_is_a_translated_error() {
    let server = Server::start(|_| Reply::new(200, webp((4, 4), [1, 2, 3, 255])));
    let dir = tempfile::tempdir().unwrap();
    let client = server.proxied();
    let folder = Arc::new(bounty_board_pictures::HttpPictureFiles::new(
        dir.path().join("pictures"),
        client.clone(),
    ));
    folder.download(URL).unwrap();
    std::fs::write(folder.path_for(URL), b"not a picture").unwrap();
    let photos = SavedPhotos::new(vec![folder as Arc<dyn PictureFiles>], client);
    let (got, logged) = logs_at(tracing::Level::WARN, || photos.jpeg(URL));
    assert_eq!(got.unwrap_err().0, t("notify.photo.unreadable"));
    assert!(
        !logged.contains("_=abc") && !ours(&logged).is_empty(),
        "{logged}"
    );
}

/// Python's `BAD_URL`: an unclosed IPv6 bracket, an address that can't be read.
const BAD_URL: &str = "http://[bad/picture.webp?_=secret";

#[test]
fn regression_an_address_that_cannot_be_split_still_gives_the_translated_fetch_error() {
    // Logging the address read it again inside the error handling; its error replaced the NotifyError.
    let (got, logged) = logs_at(tracing::Level::WARN, || {
        SavedPhotos::new(Vec::new(), direct()).jpeg(BAD_URL)
    });
    assert_eq!(got.unwrap_err().0, t("notify.photo.unavailable"));
    assert!(
        logged.contains(BAD_ADDRESS) && !logged.contains("secret"),
        "{logged}"
    );
    let lines: Vec<&str> = logged.lines().collect();
    assert!(
        lines.len() == 1 && lines[0].contains("WARN") && lines[0].contains(TARGET),
        "{logged}"
    );
}

#[test]
fn regression_an_address_that_cannot_be_split_still_gives_the_translated_unreadable_error() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("copy.webp");
    std::fs::write(&broken, b"not a picture").unwrap();
    let photos = SavedPhotos::new(vec![Arc::new(SavedAt(broken))], direct());
    let (got, logged) = logs_at(tracing::Level::WARN, || photos.jpeg(BAD_URL));
    assert_eq!(got.unwrap_err().0, t("notify.photo.unreadable"));
    assert!(
        logged.contains(BAD_ADDRESS) && !logged.contains("secret"),
        "{logged}"
    );
}

#[test]
fn unit_a_saved_copy_that_is_gone_is_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let photos = SavedPhotos::new(
        vec![Arc::new(SavedAt(dir.path().join("gone.webp")))],
        direct(),
    );
    assert_eq!(
        photos.jpeg(URL).unwrap_err().0,
        t("notify.photo.unreadable")
    );
}

#[test]
fn test_plain_shows_no_query_or_user_info() {
    let cases = [
        ("https://x.test/a/b.webp?_=abc", "https://x.test/a/b.webp"),
        ("https://user:pw@x.test/a.webp", "https://x.test/a.webp"),
        ("http://x.test:8080/a.webp#top", "http://x.test:8080/a.webp"),
        ("http://[bad", BAD_ADDRESS),
    ];
    for (url, shown) in cases {
        assert_eq!(plain(url), shown, "{url}");
    }
}

#[test]
fn unit_plain_splits_as_python_urlsplit_did() {
    // each expected value is what Python 3.12's `_plain` (urllib.parse.urlsplit) gave for the address
    let cases = [
        ("HTTPS://X.Test:443/a.webp", "https://X.Test:443/a.webp"),
        (
            "http://b\u{fc}cher.test/a.png",
            "http://b\u{fc}cher.test/a.png",
        ),
        ("/relative/path?q=1", ":///relative/path"),
        ("no-scheme.test/a", "://no-scheme.test/a"),
        ("  https://x.test/a\tb\n.png?q", "https://x.test/ab.png"),
        ("\0 http://x.test/", "http://x.test/"),
        ("https://[::1]:8080/a", "https://[::1]:8080/a"),
        ("https://[::1%eth0]/a", "https://[::1%eth0]/a"),
        ("https://[::ffff:1.2.3.4]/a", "https://[::ffff:1.2.3.4]/a"),
        ("https://[v1.x]/a", "https://[v1.x]/a"),
        ("https://[::1]/a@b", "https://[::1]/a@b"),
        ("https://h:p@[::1]:x/a", "https://[::1]:x/a"),
        ("1http://x.test/a", "://1http://x.test/a"),
        ("ht@tp://x.test/a", "://ht@tp://x.test/a"),
        ("mailto:a@b.test", "mailto://a@b.test"),
        ("https://a@b@x.test/p#f?q", "https://x.test/p"),
        ("https://x.test", "https://x.test"),
        ("https://x.test?q", "https://x.test"),
        ("https://x.test/a#b?c", "https://x.test/a"),
        ("https://x\u{e9}.test/a", "https://x\u{e9}.test/a"),
        ("", "://"),
        ("x:", "x://"),
    ];
    for (url, shown) in cases {
        assert_eq!(plain(url), shown, "{url:?}");
    }
}

#[test]
fn unit_plain_refuses_what_python_urlsplit_refused() {
    let refused = [
        "https://[::1%]/a",
        "https://[::1%a%b]/a",
        "https://[1.2.3.4]/a",
        "https://[vz.x]/a",
        "https://[v1.]/a",
        "https://[V1.x]/a",
        "https://[v1]/a",
        "https://a[::1]/a",
        "https://[::1]x/a",
        "http://[::1]]/a",
        "http://[::1",
        "http://::1]/a",
        "https://u[x]@host/a",
        "https://[::1]@x.test/a",
        "https://x\u{2100}.test/a",
        "https://x\u{ff0f}.test/a",
    ];
    for url in refused {
        assert_eq!(plain(url), BAD_ADDRESS, "{url:?}");
    }
}

proptest::proptest! {
    #[test]
    fn property_plain_never_shows_a_query(path in "[a-z/]{0,12}", query in "[a-z0-9=&]{1,12}") {
        let shown = plain(&format!("https://x.test/{path}?{query}"));
        proptest::prop_assert!(!shown.contains('?') && shown.starts_with("https://x.test/"));
    }
}
