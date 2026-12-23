/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:24.074750
+ Revised: 	2026/12/15 20:31:39.141107
*/

//! `test_toast_safety.py`: links, XML-invalid characters. (PowerShell's path and output decoding are exempt: no
//! PowerShell runs.)

use super::message;
use crate::toast::toast_xml;
use bounty_board_core::log_capture::logs_at;

const TARGET: &str = "bounty_board::notify::toast";

#[test]
fn regression_control_characters_are_stripped_from_the_toast_xml() {
    // Escaping leaves control characters in, and XML 1.0 refuses them: LoadXml failed the whole toast.
    let xml = toast_xml(&message(
        "Ti\u{0}tle\u{b}\u{fffe}",
        &["li\u{1f}ne"],
        "b",
        "https://x.test/a\u{8}",
    ));
    assert!(
        !xml.chars()
            .any(|c| "\u{0}\u{b}\u{1f}\u{8}\u{fffe}".contains(c)),
        "{xml}"
    );
    assert!(xml.contains("Title") && xml.contains("line"), "{xml}");
}

#[test]
fn test_tabs_and_line_breaks_stay_in_the_toast_xml() {
    assert!(toast_xml(&message("t", &["a\tb\nc"], "b", "")).contains("a\tb\nc"));
}

#[test]
fn regression_a_toast_link_that_is_not_http_is_left_out() {
    // launch=<link> handed any scheme to Windows when the toast was clicked.
    for link in [
        "file:///C:/Windows/win.ini",
        "ms-msdt:/id",
        "-x",
        "https://",
        "javascript:alert(1)",
    ] {
        let (xml, logged) = logs_at(tracing::Level::TRACE, || {
            toast_xml(&message("t", &["l"], "b", link))
        });
        assert!(
            !xml.contains("launch=") && !logged.contains(link),
            "{link}: {xml} {logged}"
        );
        let lines: Vec<&str> = logged.lines().collect();
        assert_eq!(lines.len(), 1, "{logged}");
        assert!(
            lines[0].contains("WARN") && lines[0].contains(TARGET),
            "{logged}"
        );
    }
}

#[test]
fn test_an_https_link_still_opens_from_the_toast() {
    let xml = toast_xml(&message("t", &["l"], "b", "https://x.test/a?b=1&c=2"));
    assert!(
        xml.contains(r#"launch="https://x.test/a?b=1&amp;c=2""#),
        "{xml}"
    );
}

#[test]
fn unit_the_second_line_is_cut_at_its_limit_in_characters() {
    let long = "é".repeat(300);
    let xml = toast_xml(&message("t", &[&long], "b", ""));
    assert!(
        xml.contains(&format!("<text>{}</text>", "é".repeat(250))),
        "{xml}"
    );
}

#[test]
fn unit_markup_and_quotes_are_escaped_as_text() {
    let xml = toast_xml(&message(r#"<b>"Luffy's"</b>"#, &["a > b"], "b", ""));
    assert!(
        xml.contains("&lt;b&gt;&quot;Luffy&#x27;s&quot;&lt;/b&gt;") && xml.contains("a &gt; b"),
        "{xml}"
    );
}
